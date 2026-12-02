# Changelog

## [Unreleased]

### Added
- Design generation for culvert pipes (circular, under an embankment), pump station wet wells, swales and rain gardens, and carparks. Each has three alternatives, geometry, quantities and compliance rules (`engines/generator.rs`, `engines/compliance.rs`). The swale and carpark also link from their project templates.
- Release workflow (`.github/workflows/release.yml`): on a version tag it builds binaries for Linux, Windows and macOS, attaches them to a GitHub release, and pushes a GHCR image. It has not run yet.
- Frontend permission helper (`lib/permissions.ts`). Viewer, contractor and supplier users no longer see create, edit or archive actions on the master-data and template screens.
- Confirmation dialog (`ui/ConfirmDialog`, `useConfirm`) in place of the browser's confirm box.
- Materials CSV import (`POST /api/materials/import`): all or nothing, with every row error listed.
- Clients and suppliers CSV import (`POST /api/clients/import`, `POST /api/suppliers/import`), with the same all-or-nothing rule.
- API keys (`/api/api-keys`): read-only, hashed, shown once, revocable, sent in `X-Api-Key`.
- Estimate and task CSV import per project (`POST /api/projects/{id}/estimates/import`, `POST /api/projects/{id}/tasks/import`), with the same all-or-nothing rule.
- Navigation covers every page, and the audit log (`/audit`) and compliance checker (`/compliance`) are mounted.

- Retaining walls: stone-faced gravity, stone-filled crib, timber pole, steel and vinyl sheet pile, soldier pile, MSE, soil nail and counterfort options. Vinyl, soldier pile, MSE, soil nail and counterfort use generic numbers for finetuning. Timber and sheet pile walls are designed as cantilevers, not refused.

### Fixed
- Uploads: a failed request removes the file it wrote.
- The assistant uses the configured AI provider, and rejects a `project_id` outside the caller's organisation.
- Dashboard charts and the feasibility page no longer show invented figures.
- Schedule dates no longer shift a day in some time zones.
- Procurement's default PO number is built from the shared date helper.

### Changed
- The backend is a Rust service (`backend-rs/`, Actix-web and sqlx). The HTTP contract is unchanged, and the contract suite in `tests/` runs against it.
- Design generation covers six types, and `bridge_span` (a solid-slab bridge) was added. Its checks follow AS 5100 in outline and are indicative.
- Live material prices are reference rates with no movement, because no supplier feed is connected.
- Dashboard figures come from the server. Estimate, schedule, procurement, report and digital twin screens load through TanStack Query.

### Security and correctness
- Role checks on every mutating route. Viewers are read-only, and report approval needs an approver role.
- Report status follows a fixed workflow. Approval and rejection record the decider.
- Inactive accounts are refused. Tokens are refused after a password change.
- Sign-up needs an organisation. Joining one waits for an owner to activate the account.
- Uploads: wider blocklist, content must match the declared type, and download and delete routes exist.
- WebSocket: the token is no longer in the URL, locks are per project, and message size and rate are limited.
- Archived projects are hidden. Empty update bodies return 422. Audit rows are written for the remaining write routes.
- The server refuses to start without `SECRET_KEY` (except `TESTING=true`).

### Added
- Comment edit and delete, project version restore, sensor update and threshold alerts.
- Rate limits on sign-in, password change, AI assist, design generation and uploads.

### Removed
- Stale planning notes moved to `docs/archive/`.

## [1.0.0] - 2026-05-07

### Added
- Initial release of TPT Infrastructure Engineer Platform
- Project workspace with CRUD, version control, activity feed, file attachments, and commenting
- 2D Drawing Board with Fabric.js canvas, snapping, dimensioning, layers, annotations
- 3D Scene Viewer with Three.js
- AI Design Generator with parametric templates and structural validation
- Materials Database with classification, properties, regional pricing, supplier info, carbon tracking
- Trade Breakdown System with WBS generator and labour/plant databases
- Cost Estimator with quantity take-off, overhead/profit, contingency, escalation
- CPM Timeline Scheduler with Gantt chart, resource levelling, milestone tracking
- Feasibility Engine with geotechnical, environmental, hydrological, traffic analysis
- Risk Analysis with register, Monte Carlo simulation, mitigation planning
- Report Generator with PDF/Excel export and approval workflow
- Procurement & Purchase Order System with BOM, tender packages, supplier comparison
- CAD/BIM bi-directional integration (DXF, DWG, IFC)
- AI Assistant with multi-provider support (OpenAI, Anthropic, Grok, OpenRouter)
- Real-time collaboration with WebSocket presence, live cursors, document locking
- Notification system with @mentions and in-app alerts
- Role-based access control (Owner, Engineer, PM, Surveyor, etc.)
- i18n support with English and Māori translations
- Full test suite, Docker deployment, and CI/CD pipeline

### Fixed
- Frontend router now imports actual page components instead of placeholder divs
- Removed `Base.metadata.create_all()` on startup — now uses Alembic migrations
- Fixed TrustedHostMiddleware wildcard `["*"]` — now reads from env with safe default
- Extracted ConnectionManager (~170 lines) from main.py into dedicated module
- Replaced `__import__('math')` hack with proper `import math` in engineers.py
- Fixed redundant file hash initialization in upload handler
- Added frontend nginx service to docker-compose.yml
- Switched hardcoded DB credentials to environment variables in docker-compose
- Added `skip`/`limit` pagination with `X-Total-Count` header to list endpoints
- Updated setup documentation with .env creation and Alembic migration steps