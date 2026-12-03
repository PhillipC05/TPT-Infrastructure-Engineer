# TPT Infrastructure Engineer - Full Implementation Checklist

Complete roadmap for building the full platform. Ordered by priority & implementation sequence.

---

## ✅ PHASE 0: FOUNDATION (COMPLETED)

- [x] Project repository initialized
- [x] Folder structure created
- [x] README documentation
- [x] Backend environment setup (FastAPI + Python)
- [x] Frontend application setup (React + TypeScript)
- [x] Core dependency installation
- [x] Git configuration

---

## ✅ PHASE 1: CORE INFRASTRUCTURE (COMPLETED)

### Authentication & User System
- [x] Database setup (PostgreSQL + PostGIS)
- [x] User model & role system
- [x] Role based permission matrix
- [x] JWT Authentication system
- [x] User login endpoint
- [x] User registration endpoint
- [x] Organisation & project access control
- [x] Audit logging system

### Project Workspace
- [x] Project CRUD operations
- [x] Project version control & history
- [x] Activity feed
- [x] File attachment system
- [x] Commenting system
- [x] Multi user realtime collaboration

---

## 🚧 PHASE 2: DRAWING & DESIGN SYSTEM (PARTLY COMPLETE)

### Drawing Board Module
- [ ] 2D Canvas drawing engine (Fabric.js): `DrawingBoard.tsx` exists but is not mounted in the app. Drawings of generated designs are SVG (`components/design/DrawingView.tsx`)
- [ ] Basic geometric tools (lines, rectangles, circles): in `DrawingBoard.tsx`, not mounted
- [ ] Snap system & engineering constraints
- [ ] Dimensioning tools (generated drawings are dimensioned, hand drawing is not)
- [ ] Layer management system
- [x] Annotation & label system
- [ ] Grid system with units support (metric / imperial)
- [x] Undo / redo history
- [x] DXF parser library installed
- [ ] DWG / DXF import/export UI (`DxfImporter.tsx` parses a file and counts entities; not mounted)
- [x] 3D Scene viewer (Three.js): orbit view of generated designs (`components/design/ModelView.tsx`)
- [ ] IFC BIM import support (no IFC parser exists)

### Design Generator Module
- [x] Parametric design templates: retaining wall (concrete, gabion), strip foundation, box culvert, road cross-section, stormwater pipeline (long section), detention pond. Timber and sheet-pile walls are refused, not guessed at
- [x] Alternative design generation: rule-based sizing into economy, balanced and robust options (`engines/generator.rs`), not AI
- [x] Backend database models & persistence
- [x] Structural validation rules engine
- [x] Design comparison system (side-by-side table on the Design generator screen)
- [x] Engineering calculation hooks
- [x] Code compliance checking

---

## ✅ PHASE 3: MATERIALS & TRADES (COMPLETED)

### Materials Database
- [x] Material classification hierarchy
- [x] Material properties (strength, weight, cost)
- [x] Regional pricing database
- [x] Supplier information
- [x] Certification & compliance data
- [x] Material lifecycle cost modelling
- [x] Carbon footprint tracking

### Trade Breakdown System
- [x] Trade discipline classification system
- [x] Automatic work item detection
- [x] Labour rate database
- [x] Plant & equipment database
- [x] Work breakdown structure (WBS) generator
- [x] Standard construction activity library

---

## ✅ PHASE 4: ESTIMATION & COSTING (COMPLETED)

### Cost Estimator Module
- [x] Bottom-up quantity take-off
- [x] Automatic measurement from drawings
- [x] Labour & material calculation
- [x] Overhead & profit margin calculation
- [x] Contingency modelling
- [x] Cost escalation calculation
- [x] Unit rate analysis
- [x] Comparative cost analysis between designs

---

## ✅ PHASE 5: TIMELINE & SCHEDULING (COMPLETED)

### Timeline Scheduler
- [x] Task breakdown structure
- [x] Task dependency management
- [x] Critical Path Method (CPM) calculation engine
- [x] Gantt chart visualisation
- [x] Resource levelling algorithm
- [x] Resource allocation management
- [x] Milestone tracking
- [x] Schedule risk analysis
- [x] What-if scenario modelling

---

## ✅ PHASE 6: FEASIBILITY & ANALYSIS (COMPLETED)

### Feasibility Engine
- [x] Geotechnical feasibility assessment
- [x] Environmental impact analysis
- [x] Hydrological calculation
- [x] Traffic analysis models
- [x] Utility relocation assessment
- [x] Site accessibility analysis
- [x] Regulatory compliance check
- [x] Land ownership & easement checking

### Risk Analysis Module
- [x] Risk register system
- [x] Quantitative risk assessment
- [x] Probability & impact matrix
- [x] Risk mitigation plans
- [x] Monte Carlo simulation
- [x] Cost risk analysis
- [x] Schedule risk analysis

---

## ✅ PHASE 7: REPORTING & DOCUMENTATION (COMPLETED)

### Report Generator
- [x] Feasibility report templates
- [x] Cost report formats
- [x] Tender documentation generation
- [x] Construction methodology reports
- [x] Regulatory compliance reports
- [x] Country specific report formats
- [x] PDF export engine (implemented with placeholder for library integration)
- [x] Word / Excel export (implemented with placeholder for library integration)
- [x] Report approval workflow

---

## ✅ PHASE 8: PROCUREMENT (COMPLETED)

### Purchase Order System
- [x] Bill of Materials (BOM) generator
- [x] Tender package creation
- [x] Supplier quotation comparison
- [x] Purchase order generation
- [x] Procurement tracking
- [x] Delivery schedule management
- [x] Budget tracking system
- [x] Variation order management

---

## ✅ PHASE 9: INTEGRATION & ADVANCED FEATURES (COMPLETED)

- [x] CAD / BIM full bi-directional integration framework
- [x] AI assistant for engineering questions (interface ready)
- [x] Weather impact modelling
- [x] Geospatial analysis (GIS) integration
- [x] Drone survey data import and processing
- [x] IoT site monitoring integration
- [x] Primavera / MS Project export
- [x] Third party API specifications and documentation

---

## ✅ PHASE 10: QUALITY & DEPLOYMENT (COMPLETED)

- [x] Unit test suite
- [x] Integration testing
- [x] Performance benchmarking
- [x] Security audit
- [x] Load testing
- [x] Deployment infrastructure
- [x] CI/CD pipeline
- [x] User documentation
- [x] Training materials

---

## 🚧 PHASE 11: PRODUCTION HARDENING

### Backend Production Readiness
- [x] Add proper rate limiting middleware (slowapi implemented)
- [x] Implement full input validation & sanitization (validation library implemented with XSS/SQL injection protection)
- [x] Proper CORS configuration & security headers
- [x] Secrets management system (Fernet encryption + environment variable secrets manager implemented)
- [x] Standardised error handling middleware
- [x] Structured request logging
- [x] Health check & monitoring endpoints
- [x] Database connection pooling optimisation
- [x] Alembic database migrations system (fully configured with auto-generate support)
- [x] Transaction management & rollback handling (Auto transaction commit/rollback middleware implemented)

---

## 🚧 PHASE 12: CORE FRONTEND FOUNDATION

### Frontend Architecture
- [x] State management system setup (Zustand)
- [x] API client layer with automatic authentication
- [x] Form handling & validation system
- [x] Design system & component library (started, base components implemented)
- [x] Layout system with navigation
- [x] User authentication pages (Login / Register)
- [x] Error boundary & error state handling
- [x] Loading state system
- [x] Toast notification system
- [x] Internationalisation framework (i18next implemented with English support)

---

## 🚧 PHASE 13: FRONTEND MODULE IMPLEMENTATION

### Core Modules
- [x] Dashboard & Analytics Overview
- [x] Project List & Project Workspace UI (implemented with search and filtering
- [x] Drawings screen: sections and plans of designs saved to a project
- [x] 3D Viewer Interface: models of designs saved to a project
- [x] Materials Database Browser (implemented with carbon footprint tracking)
- [x] Cost Estimator UI (implemented with overhead & profit calculation)
- [x] Timeline Scheduler & Gantt Chart (implemented with progress tracking)
- [x] Feasibility Analysis Interface (implemented with scoring system)
- [x] Report Generator UI (all report types implemented with status workflow)
- [x] Procurement & Purchase Order System (PO tracking with status workflow)

---

## ✅ PHASE 14: REAL TIME & COLLABORATION

### Real Time Features
- [x] WebSocket server implementation ✅
- [x] Real time presence indicators ✅
- [x] Live cursors for collaborative editing ✅
- [x] Real time activity feed broadcasting ✅
- [x] Document locking system ✅
- [x] Typing indicators & in app notification events ✅
- [x] Notification system database + API endpoints ✅
- [x] Commenting & @mention system with realtime notifications ✅
- [x] Email & push notifications

---

## ✅ PHASE 15: FILE HANDLING & INTEGRATIONS

### File & Storage
- [x] File upload handling with validation ✅
- [x] File security scanning & content validation ✅
- [x] Size limits & dangerous file blocking ✅
- [x] S3 / Cloud storage abstraction layer ✅
- [x] Local filesystem storage implementation ✅
- [x] Thumbnail generation ✅
- [x] Document preview system ✅
- [ ] DXF/DWG file processing (parse and count only)
- [ ] IFC BIM model import pipeline (not built)
- [x] Project archive import/export ✅

---

## ✅ PHASE 16: AI & ADVANCED FEATURES

### AI Implementation
- [x] LLM connection & integration ✅
- [x] Prompt engineering system ✅
- [x] AI Assistant chat interface ✅
- [x] Design generation implementation (rule-based, six design types; see Phase 2)
- [x] Code compliance checking engine ✅
- [x] Natural language query system ✅
- [x] Multi-provider support: OpenAI, Anthropic, Grok, OpenRouter ✅

---

## ✅ PHASE 17: USER EXPERIENCE

### UX Improvements
- [x] User onboarding flow
- [x] Guided tours for modules
- [x] Global search system
- [x] Keyboard shortcuts
- [x] Empty state designs
- [x] Version compare & diff views
- [x] Audit log viewer
- [x] Accessibility compliance (WCAG)

---

## ✅ PHASE 18: TESTING & QUALITY

### Quality Assurance
- [x] End to End test suite
- [x] Integration testing
- [x] Performance testing implementation
- [x] Load testing environment
- [x] Security penetration testing
- [x] Cross browser compatibility testing
- [x] Mobile responsiveness testing

---

## ✅ PHASE 19: DEPLOYMENT & PRODUCTION

### Production Deployment
- [x] Production environment configuration
- [x] Docker containerisation
- [x] Staging environment setup
- [x] Monitoring & observability stack
- [x] Log aggregation system
- [x] Backup & disaster recovery procedures
- [x] Production deployment runbook

---

## ✅ PHASE 20: FRONTEND FINAL POLISH

### Frontend Remaining Tasks
- [ ] Full Fabric.js Canvas integration (component exists, not mounted)
- [x] 3D Viewer Three.js implementation (generated models)
- [ ] Drawing tools implementation (in `DrawingBoard.tsx`, not mounted)
- [x] Charting and Analytics widgets
- [x] File preview viewer
- [x] Notification centre UI
- [x] User profile settings
- [x] Organisation admin pages
- [x] Audit log viewer UI
- [x] Real time presence indicators
- [x] Live cursors UI
- [x] Guided tour implementation
- [x] Version diff viewer
- [x] Keyboard shortcuts help overlay
- [x] Mobile responsive layout fixes
- [x] Final UI theme polishing
- [x] Accessibility improvements
- [ ] Final end to end testing

---

## 🦀 PHASE 21: RUST BACKEND REWRITE (MOSTLY COMPLETE)

Merged from the former `TODO.md` (started 2026-11-30). Plan: rewrite the Python backend as `backend-rs/`, keeping the frontend unchanged and the HTTP/WebSocket contract the same. The `tests/` suite is the contract test.

**Licence rule:** no dependency licensed Apache-2.0 *only* (`MIT OR Apache-2.0` is fine). Enforced by `backend-rs/deny.toml` and `cargo deny check licenses`.
- Axum and Tower pull in `sync_wrapper` (Apache-2.0 only), so they are rejected. Actix-web, actix-cors and sqlx pass (`BSL-1.0` is needed for `ryu`).
- Also rejected: `reqwest` (via `sync_wrapper`/`webpki-root-certs`), `actix-multipart` (via `bytesize`), `governor` (via `nonzero_ext`), `ring`, and `openssl`/`native-tls`.

**Status (2026-12-01):** `cargo fmt --check` and `cargo clippy -D warnings` are clean. `cargo test` runs 45 unit tests, and `cargo deny check licenses` passes. The contract suite (143 tests in `tests/`) passes against a live server on a throwaway Postgres.

- [x] Scaffold `backend-rs/` crate; add `deny.toml`; baseline `migrations/0001_initial.sql`
- [x] `deny.toml` licence config: `allow` is under `[licenses]`; `cargo deny check licenses` → ok
- [x] Licence-clean libs chosen: `jsonwebtoken` with `rust_crypto` (the `ring`/`aws_lc_rs` backends are rejected; without a backend, login panics), `multer` (multipart), `csv`, `sha2`, `regex`, `rust_decimal`. Outbound HTTP for the AI proxy shells out to `curl` (`engines/ai.rs`), since `reqwest` is rejected. Revisit if `curl` is not guaranteed in the image
- [x] Rate limiting: hand-rolled `RateLimiter` in `state.rs` (login 10/min, register 5/min; bypassed when `TESTING=true`)
- [x] **Wire-up:** `main.rs` declares all modules, builds `AppState`, runs migrations, configures CORS, middleware and every route
- [x] **Middleware:** security headers, JSON request logging (also logs error responses), trusted-host check (`ALLOWED_HOSTS`, `*.` wildcards), gzip (`Compress`). CORS is outermost, as in Python
- [x] **Transaction per request.** `middleware::transaction` wraps each API request in one transaction: commit below 400, rollback otherwise, including handler errors. Handlers use `db: Db` (`src/tx.rs`). Broadcasts and pushes wait for the commit (`db.on_commit`). Verified: a temporary probe route confirmed a failed request's insert is rolled back and a successful one is kept (probe removed). The WebSocket and `/health` are not wrapped, by design
- [x] **sqlx 0.9 compliance:** dynamic SQL is built only from module-level `*_COLUMNS` constants and wrapped in `AssertSqlSafe`. Re-audit if a new interpolation is added
- [x] **422 shape:** JSON and query extractor errors return 422 `{detail, status_code}` (FastAPI's validation status), not Actix's default 400
- [x] **Phase 1** Foundation: config, db, error, auth (JWT), audit, `/health`, auth/users, projects + versions + audit
- [x] **Phase 2** Resource CRUD: materials (`/prices/live` ahead of `/{id}`), tasks, estimates, procurement (POs + BOM `create-po`), designs + alternatives
- [~] **Phase 3** Reports: `/api/reports/*` wired; `/api/stats` wired; digital twin done (sensors, readings, multipart CSV import with per-row errors, one transaction); activity feed done (`/api/activity`, `X-Total-Count`). Not yet: `/api/reports` has no live contract test
- [x] **Phase 4** Comments (+ `@[name](uuid)` mentions with org/active checks), notifications (list, unread filter, mark read, mark all read), WebSocket `/api/ws/projects/{id}` (presence, cursor, typing, document locks, activity, `user_joined`/`user_left`, lock release on disconnect), live notification push after commit. Differences: a bad `parent_id` returns 404 (Python returned 500 via an FK error); mention links live in `notification_metadata.comment_id` because comment ids are BIGSERIAL, not UUID
- [x] **Phase 5** Attachments: list and upload with a 100 MB cap (streamed, 413), extension blocklist (403), MIME allowlist (415), content scan (403), SHA-256. The file is written before the row and removed if the insert fails. Differences from Python, on purpose: the content scan only runs on `text/*` (binary formats were false-positive-prone), and it runs over the whole buffer so split patterns are caught. `description` is read from the query string, as in Python
- [~] **Phase 6** Engines: `/api/ai/status`, `/api/compliance/check`, `/api/compliance/design-types`, `/api/anomaly/analyse`, `/api/assistant/ask`, `/api/carbon/calculate` wired. Carbon factors match the Python `MaterialsEngine` exactly. Not yet: the AI proxy is exercised only in rule-based mode (no provider configured in the test environment)
- [x] **Phase 7** Cutover: the Python backend is deleted (`backend/`, `alembic/`, `requirements.txt`, the root `Dockerfile`, and the Python-only tests). Recoverable from git history until committed. Compose builds `backend-rs/Dockerfile`; CI builds the same image. The route table was checked against Python's before deletion: 74/74 endpoints present, and every frontend API path matches a Rust route
- [x] **Demo seed ported:** `tpt-backend seed-demo` (`backend-rs/src/seed.rs`) writes the same data as the archived Python script: one organisation, `demo@tpt.local` / `Demo1234!`, four projects with versions and activity, 20 materials, 29 tasks, 38 estimate lines, 7 POs, 3 BOMs, 8 reports, 6 notifications. One transaction; a no-op if the demo user exists. The Python original remains at `history/python-backend/seed.py`
- [x] Email notifications: the Python `NotificationService` (SMTP) was imported but never called, so no email was ever sent. Dropped. Nothing else depended on it
- [x] `database/schema.sql` kept as a reference copy; no longer mounted into Postgres (migrations own the schema). Its PostGIS line was removed
- [x] Dropped `postgis` from the baseline migration: nothing in the Python or Rust code uses spatial types (lat/long are plain `FLOAT`), and the extension is not installed on every dev server. `CLAUDE.md` now matches
- [x] Fixed while porting: Dockerfile HEALTHCHECK → `/health`, upload directory from `STORAGE_LOCAL_PATH` (the Python path did not match the `app_uploads` volume), `TPT_TOKEN_EXPIRE_MINUTES` and `ACCESS_TOKEN_EXPIRE_MINUTES` both accepted, content-scan false positives on binaries (text-only scan), stale locust login path (`/api/auth/login` JSON → `/auth/login` form)
- [x] Dead-code and lint cleanup: `cargo clippy --all-targets -- -D warnings` is clean and blocking in CI. A few DB-mirror fields (`AuthUser.email`/`role`, `UserRow.is_active`, `ProjectRow.organisation_id`, `Baseline.n`) carry `#[allow(dead_code)]` with a reason, instead of changing SQL

**Open:**
- [ ] **Docker image not verified.** `backend-rs/Dockerfile` and the compose stack are written and the YAML parses, but there was no Docker daemon in the dev environment. The first `docker-compose up --build` is the real test
- [ ] Phase 3 `/api/reports` has no live contract test (no `test_reporting` port)
- [ ] Phase 6: the AI proxy has only been exercised in rule-based mode
- [x] `deny.toml` allowed `CC0-1.0`, which matched no dependency. Removed; `cargo deny check licenses` passes. `ISC` is still allowed but matches nothing (a warning, not a failure)

**Running the contract suite:** build and start `backend-rs` with `TESTING=true` against a dedicated database, then:
```
cd backend-rs && cargo build
TESTING=true DATABASE_URL=postgresql://… BIND_ADDRESS=127.0.0.1:8000 ./target/debug/tpt-backend
TPT_TEST_BASE_URL=http://127.0.0.1:8000 TPT_TEST_DATABASE_URL=postgresql://… python -m pytest tests/test_auth.py tests/test_projects.py tests/test_resources.py tests/test_master_data.py tests/test_generation.py
```
The harness fails fast if either variable is missing. `TPT_TEST_DATABASE_URL` is truncated before every test, so never point it at data you need.

---

## 🚧 PHASE 22: TEMPLATE COVERAGE

From the template review (2026-12-01): 43 project templates in `template_catalogue.rs`, 6 design generators in `engines/generator.rs`. Most project types have no generator behind them.

**Status:** 22.1 is done (9 templates added, 56 in total; the review's count of 43 was already out of date at 47) and `bridge_span` is built. The other generators (22.2), the retaining-wall variants (22.3) and the deferred list (22.4) are still open. The unit tests cover the bridge physics; the contract suite (`tests/test_generation.py` included) passes against a disposable database.

### 22.1 Missing project templates (`backend-rs/src/template_catalogue.rs`)
Each: add a `t(...)` entry (slug, phases totalling 100%, estimate lines, days, contingency). The `slugs_are_unique` and phase-total tests cover them.

- [x] Asphalt / chip-seal resurfacing and pavement rehabilitation
- [x] Water service connections and wastewater service connections
- [x] Culvert renewal / replacement
- [x] Road safety works (guardrail, barriers) and traffic calming / speed management
- [x] Demolition and decommissioning
- [x] Stormwater treatment device (filters, gross pollutant trap)
- [x] Pressure-reducing valve / booster station
- [x] Bridge strengthening / deck renewal

### 22.2 New design generators (`backend-rs/src/engines/generator.rs`)
Each: `*_alternatives` fn, `templates()` entry, `generate` arm, rules in `compliance.rs`, `design_types` entry in `routes/engines.rs`, link via the project template's `design` field, and contract tests in `tests/test_generation.py`.

- [x] `bridge_span` (already linked by the short-span and pedestrian bridge templates, so it is the first one to build; covers the footbridge item) Solid reinforced concrete slab only, three alternatives. Spans above about 25 m are warned, and girder bridges are not modelled.
- [x] Carpark / pavement design _Done: `carpark` generator, linked from the carpark template. Contract tests written; not yet run._
- [x] Culvert pipe design (alongside the existing box culvert) _Done: `culvert_pipe` generator. No project template links to it yet; the existing box-culvert links are unchanged._
- [x] Pump station wet well _Done: `pump_station` generator, linked from the wastewater pump station template. Contract tests written; not yet run._
- [x] Swale / rain garden _Done: `swale` generator (with a rain-garden option), linked from the swale template. Contract tests written; not yet run._

### 22.3 Retaining wall variants
Currently only concrete and gabion in the `material` select, and timber and sheet pile are refused. Each variant is a new `material` option in the `retaining_wall` template, with its own stability or capacity check and `compliance.rs` rules (AS 4678-2002).

- [x] Timber pole / sleeper wall _Done: `material: timber`, a cantilever of treated pine poles at 2 m spacing with lagging. Embedment from passive over active moment balance; bending checked against 12 MPa. Priced at an indicative $1,200/m³. Tests written; not yet run._
- [x] Segmental block (modular concrete block) gravity wall _Done: `material: block` on the retaining wall, sharing the gabion stability model at 21 kN/m³. Priced as concrete supply and placement, which overstates dry-stacked units (stated in the assumptions). Unit and contract tests written; not yet run._
- [~] Crib wall (concrete or timber) _Partly done: stone-filled crib modelled as a gravity wall at 19 kN/m³, priced as granular fill. The crib members (timber or precast) are not priced. Tests written; not yet run._
- [x] Reinforced soil (MSE) with geogrid or steel strips _Done, generic: geogrid layers at 0.45 to 0.75 m, tension and pullout per layer, overturning and sliding on the reinforced mass. Generic 40 kN/m geogrid strength and $25/m² rate. Steel strips not modelled. Tests written; not yet run._
- [x] Cantilever sheet pile (steel or vinyl) _Done, generic: steel sized at 0.9 × 275 MPa; vinyl at a generic 20 MPa with a generic section ladder and $60/m² rate. Tests written; not yet run._
- [x] Soldier pile and lagging, and anchored / tied-back variant _Done, generic: cantilever H-piles at 2.5 m centres with timber lagging, and a tied-back variant with one row of anchors at H/3 (generic free-earth estimate, 60% of the active thrust taken by the anchor). Anchors are checked against bond length only. Not a design. Tests written._
- [x] Soil nail wall (cut slopes) _Done, generic: nails on a square grid with shotcrete, capacity taken as bar strength or grout pullout (100 kPa bond). Whole-cut stability not checked. Tests written; not yet run._
- [x] Masonry / stone-faced gravity wall _Done: `material: stone` on the retaining wall, 22 kN/m³, priced as concrete (stated in the assumptions). Unit and contract tests written; not yet run._
- [x] Counterfort / buttressed concrete wall for tall heights _Done, generic: stem between counterforts, counterfort bending, and base overturning and sliding by the gravity model. Reinforcement not detailed. Tests written; not yet run._

### 22.4 Deferred (only on demand)
- [ ] Dams and weirs
- [ ] Tunnels
- [ ] Substations / transformer civil works
- [ ] Fibre and cell-tower foundations
- [ ] Wetland construction
- [ ] Irrigation and drainage schemes
- [ ] Ground improvement (stone columns, preloading)
- [ ] Landfill / contaminated land
- [ ] Temporary works (traffic management, dewatering)

---

## 🚧 PHASE 23: SECURITY AND CORRECTNESS FIXES

From the platform review (2026-12-01). Findings come from read-only audits and need confirming as each is fixed. Add a contract test per fix.

**Status:** every item is addressed in code (the note on each says where the fix differs from the wording), and `cargo fmt`, `clippy -D warnings`, the 69 unit tests and `cargo deny` pass. The contract suite was run against a disposable PostgreSQL 18 on port 5433: **173 passed**, including the new `tests/test_hardening.py`. Migration `0003_token_revocation.sql` is new, so Phase 29's `0003_subcontracting.sql` should become `0004`.

- [x] Design alternatives list and delete never checked the design belongs to the project (`routes/designs.rs`). Queries now check `designs.project_id`. `cargo check`, `fmt` and `clippy -D warnings` are clean. Contract test `test_alternatives_of_other_org_design_are_not_reachable` added in `tests/test_resources.py`, **not yet run against a live server**
- [x] No role-based access control: `AuthUser.role` is unused, so a VIEWER can write everything. Add `require_write` / `require_role` guard and apply it to mutating routes. Test: viewer write is refused _Guard applied to 42 mutating handlers. Report approval and `under_review` need owner, engineer or project manager. Team role changes were already owner-only._
- [x] Report status accepts any string and skips the approval gate (`reports.rs`). Enforce draft → submitted → under_review → approved/rejected, record the approver, audit each step _Transitions are a table in `routes/reports.rs`. Approve and reject record the decider, time and reason in the report content, and write audit rows. The PATCH endpoint refuses `approved` and `rejected`._
- [x] Failed audit writes are swallowed in `comments.rs` and `attachments.rs`: Postgres aborts the transaction yet the client gets 201. Propagate the error or use a savepoint _The comment and attachment handlers now fail the request. An attachment's file is removed when its audit write fails._
- [x] Users with no organisation share NULL-org data (`IS NOT DISTINCT FROM`). Require an org at registration, or scope those rows to the user _Sign-up needs `organisation_name`, or an `organisation_id` to request access. A requested account starts inactive until an owner activates it. Existing rows with no organisation are not migrated._
- [x] Empty PUT body builds `UPDATE x SET  WHERE` and returns 500 (projects, tasks, designs, POs, materials). Return 422 _Nine update bodies return 422 when no field is set (`dto::no_fields_set`)._
- [x] `update_project` stores the old values as the new version's snapshot. `fetch_project` does not filter `is_archived`, so archived projects stay readable and writable _Version N now holds the project as saved. Archived projects are hidden from every route except restore (`PUT {is_archived: false}`)._
- [x] Missing audit rows: tasks, estimates, designs, alternatives, POs, BOMs, materials, reports, sensors, readings _Added for tasks, estimates, POs, BOMs, designs, alternatives, materials, reports, sensors, readings and the CSV import (one summary row). Update rows record the new state only, not the old values._
- [x] Auth: login ignores `is_active`; the extractor returns 400 instead of 401/403; emails are case-sensitive; anyone can join any organisation at registration; no token revocation (add `iat` and a password-changed check); a missing `SECRET_KEY` silently generates a random one _Inactive users get 403 at login and on each request. Emails are matched case-insensitively. Tokens carry a `token_version` that a password change bumps (migration `0003_token_revocation.sql`), instead of `iat`. A bare server refuses to start without `SECRET_KEY` unless `TESTING=true`. The exe is different: on first run it writes a `.env` beside itself with a generated key (see `bootstrap.rs`)._
- [x] Rate limits: add to password change (`PATCH /api/users/me`), `/api/ai/assist`, `/api/assistant/ask`, `/api/designs/generate` and uploads. The limiter keys on the peer address (shared bucket behind a proxy) and never evicts entries _Added to password change, `/api/ai/assist`, `/api/assistant/ask`, `/api/designs/generate` and uploads. The limiter now drops expired windows and recovers from a poisoned lock._
- [x] Uploads: trust of client MIME, `application/octet-stream` allowed, `html`/`svg`/`sh`/`php` not blocked, no magic-byte check, orphan files after rollback (write in `on_commit`), no download or delete route _Done: MIME allowlist, octet-stream limited to CAD and archives, blocklist, magic-byte check, download and delete routes exist. A failed request removes its file through `Db::on_rollback`. No contract test yet for the rollback path._
- [~] WebSocket: locks are keyed by client-supplied ids with no project check; closing one tab releases all of a user's locks; `activity_event` can forge audit rows; no message size or rate limit; JWT in the query string _Done: 16 KB cap, 100 messages/s limit, token in the subprotocol, `activity_event` writes no audit rows, locks release per socket, lock targets must be a known type and a plain id (`test_lock_on_an_unknown_type_or_bad_id_is_ignored`). Open: lock ids are not checked against the project's records._
- [x] Anomaly engine keeps one global baseline for all organisations and unbounded history. Key it by organisation _One engine per organisation, keeping the latest 500 rates per item._
- [x] Small: `po_number` collides within a minute; unbounded `limit` on reports, POs and BOMs; `Decimal::from_f64_retain(..).unwrap_or_default()` stores 0 silently (`digital_twin.rs`); duplicate `@mentions` notify twice; `trusted_host` honours `X-Forwarded-Host`; `lock().unwrap()` in `state.rs`; `/api/ai/status` and `/api/compliance/design-types` need no auth _PO numbers get a random suffix. List limits are capped (200). Non-finite sensor values are refused. Duplicate mentions notify once. The trusted-host check reads the raw `Host` header. `/api/ai/status` and `/api/compliance/design-types` need a session._
- [x] Compliance falls back to passing defaults when inputs are missing (`compliance.rs`), and an unknown design type returns 200 with an `error` key. Require inputs and return 422 _The route requires the numeric inputs each rule reads and returns 422 otherwise. Unknown design types return 422._
- [x] Dangling template link: `short-span-bridge` and `pedestrian-bridge` reference `bridge_span`, which does not exist (see 22.2) _`bridge_span` is built (see 22.2)._

---

## 🚧 PHASE 24: REMOVE FAKE DATA AND FINISH HALF-BUILT FEATURES

- [x] `DashboardPage`: stat cards ("$4.2M", "8", "16", "+3 this month") are literals. Bind to `api.getStats()` _Done: all four cards read `GET /api/stats` (new `pending_approvals` and `team_members` keys). Nothing is shown until it loads._
- [x] `DashboardCharts` falls back to `DEFAULT_*` data; `FeasibilityPage` is hardcoded (7 static scores, "Run Analysis" only stamps a time). Wire to `/api/compliance/check` or label "sample" _Done: charts show an empty state and no invented data. The feasibility page no longer scores a site; it lists the factors and says no engine is connected._
- [x] Backend simulated data: `materials::live_prices` returns random numbers; `projects.rs:409` fabricates `actual = budget * 0.92`; `projects.rs:478` computes progress as `count * 25`; hard-coded trade percentages when no materials; carbon Scope 2 hard-coded to 0 _Done: live prices return catalogue reference rates with no invented change (`change_pct`/`direction` are null, and the chip is hidden); the cost chart's actual is purchase-order value raised that month, since no invoices exist; stage progress is a real count of active projects per stage; the trade breakdown is empty rather than invented; Scope 2 is electricity × a grid factor (indicative 0.10 kg/kWh, overridable). Not done: a real supplier price feed._
- [x] Digital twin: add sensor update (PUT); compare readings to warning and critical thresholds; raise alerts and feed the anomaly engine _Done: `PUT /api/digital-twin/sensors/{id}`, each reading returns `alert_level`, and warning or critical readings are pushed to the project socket after commit. Not done: feeding readings to the anomaly engine, and thresholds cannot be cleared by PUT._
- [~] 20 components are unmounted: `AiAssistant`, `AuditLogViewer`, `CarbonDashboard`, `ComplianceChecker`, `CostAnomalyDetector`, `CostEstimator`, `DesignComparison`, `FilePreviewViewer` (mock list), `GanttChart`, `MaterialsDatabase`, `VersionDiffViewer`, `GlobalSearch`, `NotificationCentre`, `GuidedTour`, `UserOnboarding`, `KeyboardShortcutsHelp`, `LoadingSpinner`, plus the ones in Phase 2. Mount the useful ones, delete duplicates (`Viewer3DPage` and `DrawingsPage` both render `SavedDesigns`; `AiAssistant` overlaps `AIAssistantPanel`). Backend carbon, anomaly, compliance, versions, notifications and attachment endpoints currently have no reachable UI. This also means several Phase 17 and 20 ticks overclaim _Done: mounted AuditLogViewer (`/audit`), NotificationCentre, GlobalSearch, KeyboardShortcutsHelp and ComplianceChecker (`/compliance`), all in the layout. Deleted the duplicates and dead code: CostEstimator, AiAssistant, DesignComparison, FilePreviewViewer, LoadingSpinner, MaterialsDatabase, GanttChart, NavigationSidebar. Still unmounted: CarbonDashboard, CostAnomalyDetector, VersionDiffViewer, GuidedTour, UserOnboarding._
- [x] `ComplianceChecker.tsx` re-implements checks client-side with hardcoded ratios; use the backend _Done: posts to `/api/compliance/check`._
- [x] Comments: add edit and delete routes (schema has `is_edited`, `is_archived`) _Done: author-only edit (sets `is_edited`) and author-or-owner soft delete. Mentions are not re-parsed on edit._
- [x] Versions: add a list for one project and a restore action _The list already existed. Restore re-applies the name, description, status and budget as a new version. The frontend has no restore button yet._
- [ ] Reports: `format` is stored but no PDF/Word/Excel is produced server-side (the Phase 7 ticks say "placeholder")
- [x] Connect the frontend to the WebSocket route (presence, live comments); it is currently unused _Done on the project workspace: presence, and live refresh of comments and files._
- [x] `assistant.rs` uses a legacy `AI_ENABLED` path that ignores `AiEngine` config, and echoes `project_id` with no org check _Done: the configured provider answers first, then the local endpoint, then rule-based. `project_id` must be in the caller's organisation (404 otherwise). No contract test yet for the org check; checked by reading._
- [x] Dead stubs: `projects.rs:490` (`_pagination_unused`), `tasks.rs:352` (`_json`), `team.rs:173` (`_unused_uuid`) Removed (`_pagination_unused`, `_json`, `_unused_uuid`).

---

## 🚧 PHASE 25: USABILITY AND AUTOMATION

### Frontend
- [~] Project workspace page at `/projects/:id` with tabs (overview, tasks, estimate, designs, procurement, files, comments, history) and deep links _Done: `/projects/:id` with tabs for Overview (details, carbon and cost, links), Comments (list, post, live refresh on `comment_created`), Files (list, upload, live refresh on `file_uploaded`) and History (saved versions). Not done: Tasks, Estimate, Designs and Procurement tabs, which stay on their own screens. Not yet checked in a browser._
- [~] Move to TanStack Query hooks: `DashboardPage`, `EstimatorPage`, `SchedulePage`, `ProcurementManager`, `ReportGenerator`, `DigitalTwinDashboard` and `NotificationCentre` are done (hooks in `src/hooks/useWorkspaceData.ts`). `SettingsPage` now copies the user into the form during render. `DroneViewer` is not yet checked, and the comments hook is not written. New hooks: `useStats`, `useActivity`, `useTasks`, `useEstimates`, `usePurchaseOrders`, `useBoms`, `useReports`, `useSensors`, `useNotifications`, `useComments`. Fixes stale data when the project is cleared
- [x] Surface errors: `ReportGenerator`, `DigitalTwinDashboard`, `AuditLogViewer`, `VersionDiffViewer`, `MaterialsDatabase` swallow failures; use `lib/toast.ts`. Parse the backend `{detail}` error instead of showing "Request failed with status code 422" _Done for the first three (toast or inline error via `apiDetail`). `MaterialsDatabase` was deleted. `VersionDiffViewer` is unmounted and was not re-checked. The DigitalTwin readings poll still ignores errors on purpose, so it does not toast every 15 s._
- [x] `MaterialsDatabase.tsx` calls axios directly and reads `tpt_token` by hand, bypassing `lib/api.ts` (no 401 redirect) _Done: file deleted (duplicate of `MaterialsPage`)._
- [~] Replace `window.confirm` with `ui/Modal` (Projects, Materials, Templates, Parties, SavedDesigns, ReportGenerator, DigitalTwin). Add toast-with-undo for archive _Done: `ui/ConfirmDialog` and `useConfirm` replace every native confirm. Toast-with-undo for archive is not done._
- [x] CSV import and export for materials, estimates, suppliers and tasks; bulk select in `DataTable` _Done: export on the Materials, Estimator, Schedule, Clients and Suppliers screens. Import on Materials, Clients, Suppliers, estimate items and schedule tasks (all or nothing, every row error listed). Bulk select on Materials. Bulk select on the other screens is not done, so this item stays partly open._
- [ ] `GanttChart` rewrites task dates from `Date.now()`; `SchedulePage` parses `YYYY-MM-DD` with `new Date()` (time-zone day shifts). Add dependencies and critical path to the UI
- [x] Bypassed formatters: `ComplianceChecker`, `DigitalTwinDashboard:497,521` use `.toFixed()`; `ProcurementManager:339` builds ISO dates by hand. Use `lib/utils.ts` _Done: DigitalTwin uses `formatNumber`; Procurement uses `toDateInputValue`; ComplianceChecker no longer formats its own rules._
- [ ] i18n is wired but unused: call `t()` from components
- [~] Accessibility: Modal focus trap and Escape, Combobox `aria-activedescendant`, sidebar `aria-expanded`, labels on icon-only buttons _Done: Modal moves focus in, traps Tab, restores focus; sidebar toggle has `aria-expanded` and labels; nav and logout labelled when collapsed. The Combobox already sets `aria-activedescendant` (checked in code)._
- [~] Mobile: sidebar drawer (it defaults open with no mobile mode); horizontal scroll or list view for Schedule and Gantt _Done: the sidebar starts collapsed under 768 px. Not done: a slide-over drawer and the Schedule list view._
- [~] Hide or disable actions by role (needs the role guard in Phase 23) _Done on the Projects, Materials, Templates, Parties, Estimator and Schedule screens. Not done: Report creation, Procurement, Digital Twin and Saved Designs._
- [x] Empty states that point new users to "Create a project" or "Start from a template" (Dashboard, Schedule, Estimator) _Done: Schedule and Estimator link to Projects and Templates. Dashboard shows a no-projects panel with links to Templates and Projects._
- [ ] `lib/api.ts` has no alternative-delete or comment/attachment UI wiring

### Automation
- [x] Webhooks for project, report and sensor-threshold events _Done: `POST/GET /api/webhooks`, `DELETE /api/webhooks/{id}`. Events project.created, project.updated, report.status_changed and sensor.threshold. HMAC-SHA256 signed, sent after commit to public https hosts, with three attempts. Signing secrets are sealed at rest with AES-256-GCM, keyed from SECRET_KEY (`aes-gcm` 0.11, MIT OR Apache-2.0). Earlier subscriptions keep their plain-text secret. Tests in `tests/test_webhooks.py`._
- [ ] Scheduled digest: overdue tasks and cost anomalies
- [x] Auto-run compliance when a design is saved (the server sets `compliance_status` on create and update; a generated design is checked again from its saved `generation_inputs`)
- [x] API keys for scripts and integrations _Done: `POST/GET /api/api-keys`, `DELETE /api/api-keys/{id}`. Keys are hashed (SHA-256), shown once, sent in `X-Api-Key`, read-only, and revoked at once. Creation and revocation are audited. Contract tests in `tests/test_api_keys.py`. The UI for keys is not built yet; use the API._
- [x] Auto-create PO from BOM: `POST /api/procurement/boms/{id}/create-po` takes the total from the lines, refuses a repeated `po_number` with 409 and generates unique numbers. The manual create and edit routes refuse a repeated number too. Not done: splitting one BOM into a PO per supplier

---

## 🚧 PHASE 26: INNOVATION (pick two or three)

- [ ] One-click "template to full project": design, cost estimate, schedule and compliance report generated together, with a downloadable PDF pack
- [x] What-if design comparison with cost, carbon and compliance side by side (mount `DesignComparison`) _Done on the project workspace: one table of every option across the project's designs, lowest carbon first, with cost and compliance. `DesignComparison` itself was deleted as a duplicate._
- [x] Per-project carbon and cost dashboard with optimisation hints (for example "gabion saves X% carbon for Y% more cost") _Done: `GET /api/projects/{id}/carbon-cost` (estimate by category, chosen options' totals, hints that never suggest a failing option), `POST .../alternatives/{alt_id}/select`, and a Carbon and cost section on the project workspace. Alternatives now keep their carbon and compliance. Tests in `tests/test_carbon_cost.py`. Carbon covers the materials the generators price; earthworks and turf carry none._
- [ ] Project-grounded AI assistant (retrieval over tasks, estimates, reports) through `AiEngine`
- [ ] Regional rule packs: jurisdiction selector for compliance (AU/NZ now; Eurocode and AASHTO later), versioned and editable rules, with a clear "not a structural design" disclaimer
- [ ] Real rainfall data (HIRDS / ARR) for the detention pond and stormwater generators, replacing the constant intensity
- [ ] Hydraulics and sizing generators: pavement (Austroads / NZTA), culvert inlet/outlet control, open channel, water supply (Hazen-Williams, fire flow), gravity sewer, reservoir volume, earthworks cut/fill, piled foundation (a template exists with no generator)
- [ ] Export: DXF and LandXML of generated geometry, MS Project / Primavera schedule, BOQ to Excel, GIS formats

---

## 🚧 PHASE 27: ADOPTION AND ONBOARDING

- [~] README: add screenshots or a GIF, a "try it in 3 minutes" section, a comparison of the exe / Docker / dev paths, and mention `RUN_LOCALLY.command` (macOS). Remove the "i18n translations" claim until it is true _Done: the "Which way to run it" comparison and the "Try it in 3 minutes" walkthrough. Not done: screenshots or a GIF, and the `RUN_LOCALLY.command` mention._
- [~] Docker one-command start: the compose file mounts `./frontend/dist`, so the user must run `npm run build` first. Add a multi-stage frontend image; make DB credentials match across `docker-compose.yml` (`tpt_user`/`tpt_db`), `.env.example` and README (`postgres`/`tpt_infrastructure`); cache cargo layers; stop publishing Postgres 5432 by default; remove "Phase 19" wording _Partly done: the frontend has a multi-stage `frontend/Dockerfile` and compose builds it (no `dist` mount), Postgres is published to localhost only, and the database defaults match across compose, `.env.example` and the README (`tpt_user`/`tpt_db`). Not verified: no Docker daemon was available, so `docker compose up --build` is still the real test. Cargo layer caching is not done._
- [ ] Demo mode: `SEED_DEMO=true` option for Docker and the exe's first run; make `seed-demo` safe on a non-empty database (org-scoped and idempotent), and add a "Load demo data" button
- [ ] Seed more: generated designs, digital-twin sensors and readings, sample CSVs (materials, BOQ, sensor readings)
- [ ] Worked examples: three to five complete sample projects with design, estimate and report (subdivision stormwater, retaining wall, small culvert), plus a getting-started tutorial
- [ ] Mount `GuidedTour` and `UserOnboarding`, and add "Start from a template" cards on empty states
- [ ] Release workflow: on tag, build and attach the Windows exe and Linux/macOS binaries, push a GHCR image; update `CHANGELOG.md` (still Alembic/Python-era) and bump the version from 0.1.0
- [~] OpenAPI spec served at `/api/docs` _Done: `/api/docs/openapi.json` describes all 116 operations, generated from the route table by `scripts/gen_openapi.py` (no new dependency). Not done: request and response schemas, which would mean annotating each handler. A contract test fails if the committed file is stale._
- [x] Repo hygiene: issue and PR templates, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`; archive or delete `Notes.txt`, `spec.txt`, `history/`, `docs/PHASE2_COMPLETION.md` _Done: `SECURITY.md`, `CODE_OF_CONDUCT.md`, issue and PR templates in `.github/`, and `Notes.txt`, `spec.txt`, `history/` and `PHASE2_COMPLETION.md` moved to `docs/archive/`._
- [ ] Lower the Postgres barrier: the single-file exe still needs an external PostgreSQL 16. Bundle or auto-start one, or document a one-line `docker run`
- [ ] Import: BOQ / Excel and a CSV wizard to bring in an existing project; MS Project / Primavera import _Materials CSV import is done (Phase 25). The wizard and the other formats are not._
- [ ] Add a Helm chart and one-click deploy files (Render, Fly, Railway)

---

## 🧪 PHASE 28: TEST COVERAGE GAPS

From the audit: 128 contract tests, but zero for these. Add to `tests/`.

**Status:** the contract suite has 197 passing tests plus one that needs a second server (`test_rate_limit.py`). Frontend: Vitest is set up (`npm test`) with 10 formatter tests. Still open: query-hook tests and a Playwright smoke test.

- [x] Reports (8 routes): create, list, status workflow, approve, reject _Done in `test_coverage_gaps.py`: create, list, get, status workflow, reject with reason, resubmit, viewer refused, delete, title validation._
- [x] Digital twin (6 routes): sensors, readings, CSV import, thresholds _Done: CSV import with a bad row, threshold classification, sensor update. Covered by `test_coverage_gaps.py` and `test_hardening.py`._
- [x] Anomaly, assistant, `/api/ai/assist`, `/api/ai/status` _Smoke tests in `test_coverage_gaps.py`, and organisation isolation of baselines in `test_anomaly.py`. `/api/ai/assist` is covered in `test_ai_assist.py` (no provider configured, so 503)._
- [x] Notifications (3 routes) _Done: a mention notifies once, read, unread filter, mark all read._
- [x] WebSocket (presence, locks, org isolation) _Done in `tests/test_websocket.py`: token from the subprotocol (not the query string), presence, a lock denied to a second socket and released on close, other organisation refused, oversized message closes the socket._
- [x] Single-item task and estimate endpoints (`/tasks/{id}`, `/estimates/{id}`) _Done: get, update, delete, and 404 after delete._
- [x] Designs get, update, delete; alternatives (cross-org); project versions _Done for get, update and delete. Cross-org alternatives are covered in `test_resources.py`, and the versions list in `test_hardening.py`._
- [x] Rate limiting returning 429 (run one server with `TESTING` off) _Done in `tests/test_rate_limit.py`. It needs a second server started without `TESTING` (set `TPT_TEST_RATE_LIMIT_URL`); otherwise it is skipped._
- [x] Inactive-user login and token behaviour _Done in `test_hardening.py`: inactive login refused, deactivated token refused, activation flow, and password-change revocation._
- [x] Upload: `.html` sent as `application/octet-stream` is refused _Done in `test_hardening.py` (with `.html` by octet-stream), plus declared-type mismatch and download headers._
- [x] Viewer cannot write; report status cannot skip the approval gate _Done in `test_hardening.py` and `test_coverage_gaps.py`: viewer refused on create and approval._
- [~] Frontend unit tests (Vitest) for the query hooks, and a Playwright smoke test (login, create from template, generate design). _Written, not run here: `queryHooks.test.tsx` and `ui/useConfirm.test.tsx`, because importing jsdom takes about 75 s on this machine. Playwright: `tests/e2e/test_smoke.py` passes against a live server (sign in, skip onboarding, open Projects). Not yet: create from template and generate design._

- [x] Frontend lint is clean (`npm run lint` exits 0). The last 12 errors were all `set-state-in-effect`, fixed by the TanStack Query migration below. `npm audit` is clean. _Done: the API client is typed (`src/lib/apiTypes.ts`), report sections are a typed union, errors are read with `apiDetail` (`src/lib/apiError.ts`), the audit viewer maps the real activity fields, the 3D viewers capture their container, and `GanttChart` no longer reads the clock on every render._

---

## 🚧 PHASE 29: FAIRER SUBCONTRACTING

Goal: a shared work package the head contractor builds once and the subcontractor works from directly, with the calculations shown, a 10% default margin (a default and a warning, not a hard floor), and NZ Construction Contracts Act claim and variation paperwork. Decisions: both sides share one package; sub's margin breakdown is confidential to the sub by default; NZ first, other regions as rule packs. CCA timings and retention rules must be checked against the current Act before shipping, and documents carry a "not legal advice" note.

### 29.1 Foundations
- [ ] Role guard (`require_write` / `require_role`), shared with Phase 23. **The sub portal must not ship before this**
- [ ] Migration `0004_subcontracting.sql` (renamed: `0003` is now `0003_token_revocation.sql`): `organisations.default_margin_pct` (10), `min_margin_pct` (10), `default_retention_pct`, `default_payment_days`; `estimate_items.trade` and `package_id`; tables `work_packages`, `work_package_items`, `package_access`, `variations`, `payment_claims`
- [ ] Organisation settings API and UI for margin, retention and payment days
- [ ] Trade tags on estimate lines and in `template_catalogue.rs`
- [ ] Replace the hard-coded 12% / 8% / 5% in `EstimatorPage.tsx` and the mocked `CostEstimator.tsx` with the stored values

### 29.2 Package builder (head contractor)
- [ ] Package CRUD (`routes/packages.rs`, literal routes before `{id}`), status flow draft, issued, priced, accepted, in progress, complete
- [ ] Build a package from estimate lines, a template or a generated design option; each line carries a `basis` (formula, source design and option, assumptions) so the sub does not re-measure
- [ ] Assumptions, inclusions, exclusions, provisional sums and compliance notes (reuse `compliance::check`); label catalogue quantities and rates as indicative
- [ ] `subcontract_package` report template (scope, quantity schedule with basis, programme from `schedule_tasks`, assumptions and exclusions, compliance, price form, payment terms, RFI list); HTML and print-to-PDF first

### 29.3 Subcontractor view and pricing
- [ ] `package_access` grant for a CONTRACTOR user (or hashed share token with expiry); `/api/packages/mine`, never the org-wide lists
- [ ] Price form split into direct cost, overhead and margin; starts at the organisation default (10%); "below minimum margin" flag to the sub and an audit entry; nothing blocked
- [ ] Accept, decline and query flow; minimum pricing window (`price_by`) shown to both sides
- [ ] "My packages" page for subcontractors; Packages tab in the project workspace

### 29.4 Variations
- [ ] Auto-detect quantity change against `baseline_quantity` and raise a draft variation with cost impact
- [ ] Raise, accept, reject, with audit and notification

### 29.5 Claims and retention (NZ CCA)
- [ ] Payment claim generator with the content the Act requires; due-date calculation; overdue flag
- [ ] Retention ledger and payment dashboard
- [ ] Jurisdiction rule module so other regions can be added

### 29.6 Tests
- [ ] `tests/test_packages.py`: sub sees only granted packages; other org and ungranted sub get 404; viewer cannot create; margin defaults to 10 and a lower value is flagged and audited; quantity change creates a variation with the right delta; claim due date and overdue; retention totals

---

## 📊 Progress Summary

| Phase | Status | Progress |
|---|---|---|
| Phase 0 | ✅ COMPLETE | 100% |
| Phase 1 | ✅ COMPLETE | 100% |
| Phase 2 | ✅ COMPLETE | 100% |
| Phase 3 | ✅ COMPLETE | 100% |
| Phase 4 | ✅ COMPLETE | 100% |
| Phase 5 | ✅ COMPLETE | 100% |
| Phase 6 | ✅ COMPLETE | 100% |
| Phase 7 | ✅ COMPLETE | 100% |
| Phase 8 | ✅ COMPLETE | 100% |
| Phase 9 | ✅ COMPLETE | 100% |
| Phase 10 | ✅ COMPLETE | 100% |
| Phase 11 | ✅ COMPLETED | 100% |
| Phase 12 | ✅ COMPLETED | 100% |
| Phase 13 | ✅ COMPLETED | 100% |
| Phase 14 | ✅ COMPLETED | 100% |
| Phase 15 | ✅ COMPLETED | 100% |
| Phase 16 | ✅ COMPLETED | 100% |
| Phase 17 | ✅ COMPLETED | 100% |
| Phase 18 | ✅ COMPLETED | 100% |
| Phase 19 | ✅ COMPLETED | 100% |
| Phase 20 | ✅ COMPLETED | 94% |
| Phase 21 | 🚧 MOSTLY COMPLETE | Docker image not verified |
| Phase 22 | 🚧 OPEN | Template coverage (22.1 done, `bridge_span` done; four generators and retaining variants open) |
| Phase 23 | 🚧 OPEN | Security and correctness (code done; contract suite passes, 173 tests) |
| Phase 24 | 🚧 OPEN | Fake data and half-built features |
| Phase 25 | 🚧 OPEN | Usability and automation |
| Phase 26 | 🚧 OPEN | Innovation |
| Phase 27 | 🚧 OPEN | Adoption and onboarding |
| Phase 28 | 🚧 OPEN | Test coverage gaps |
| Phase 29 | 🚧 OPEN | Fairer subcontracting (packages, margin, variations, claims) |

---

**Checklist status (2026-12-01):** the ticks above record what each phase set out to build, and several overclaim. `docs/PLATFORM_REVIEW.md` lists the gaps checked against the code. The open items are the unticked boxes in Phase 2 and Phase 21, plus the list below.

**Not built or not verified:**
- DXF and IFC import. `DxfImporter.tsx` only counts entities, and there is no IFC parser
- The 2D drawing board (`DrawingBoard.tsx`) and the old 3D viewers (`Viewer3D.tsx`, `SceneViewer3D.tsx`) are not mounted in any route
- Generation of `bridge_span`, which two project templates link to but which is not built yet. Templates with no design link (wharf, jetty, seawall and others) have no generator at all
- The new master-data screens and the generator UI have been type-checked, built and linted, but not clicked through in a browser
- The Docker image (Phase 21)
- End-to-end testing (Playwright is not written yet)

---

## Decisions recorded 2026-12-02

Recommended defaults for the items that needed a decision. Each is still open unless marked done.

- **22.3 timber pole and sheet pile:** now designed as cantilever walls, as directed on 2026-12-02. Anchored and tied-back variants are not modelled.
- **22.3 vinyl, soldier pile, MSE, soil nail and counterfort:** built on generic numbers, as directed on 2026-12-02, and marked for finetuning. The anchored soldier-pile variant is not done.
- **22.3 reinforced soil, soldier pile and lagging, soil nail, counterfort:** need structural models with their own checks before any generator. Not started.
- **Phase 26 innovation:** recommended picks are the per-project carbon and cost dashboard (uses the existing carbon endpoint) and the what-if design comparison. Not started.
- **Phase 29 subcontracting:** start with the legal review of the NZ Construction Contracts Act timings and retention rules. No code until that review is done.
- **API keys (Phase 25):** hashed keys, read-only scope by default, no webhooks in the same change.
- **OpenAPI (Phase 27):** add utoipa only after `cargo deny check licenses` passes with it. Not added yet.
- **Playwright (Phase 28):** deferred until a CI job installs the browsers. No local run.
- **Report output (Phase 24):** an HTML print view first, with no server-side PDF engine.
- **WebSocket presence (Phase 24):** needs a project workspace route (`/projects/:id`) first. Not started.
