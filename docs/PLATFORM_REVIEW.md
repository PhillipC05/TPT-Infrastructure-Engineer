# Platform Review — TPT Infrastructure Engineer

Written for: maintainers and contributors deciding what to fix next.
Reviewed: 2026-11-30, `master` branch. Method: code reading of auth, routes, middleware, WebSocket, uploads, and frontend data flow; backend test run; cross-check of README, CLAUDE.md, TODO.md, and IMPLEMENTATION_TODO.md against the code.

Companion: [design.spec](../design.spec) defines the target behaviour referenced below.

---

## 1. Summary

The platform is broad: about 70 routes, 20+ domain modules, and most of the feature list is wired up. The biggest risk is **authorisation**. Roles are stored but never enforced, so the role model in the docs does not exist at runtime. Fix that before any multi-user or client-facing rollout.

Backend tests pass (85/85). Coverage of `main.py` is 60%. Frontend lint could not be run during this review because `node_modules` is not installed.

---

## 2. Bugs and Security Findings

Severity: **High** = exploitable or data-corrupting now. **Med** = real defect with limited blast radius. **Low** = hygiene.

### High

**B-1. Roles are not enforced on any route.**
`UserRole` is assigned at registration (`main.py:188, 205`) and returned in `/auth/me`, but no endpoint checks it. A user with `VIEWER` can create, edit, and delete projects, POs, and designs.
*Fix:* add `require_role(*roles)` dependency; apply to every mutating route per design.spec §4.2; add tests that assert 403 for each denied role.

**B-2. Anyone who knows an organisation ID can join it.**
`/auth/register` with `organisation_id` joins the org immediately as `VIEWER` (`main.py:187–199`). Because list endpoints filter only by org, a viewer reads every project in that org. Org IDs are UUIDs, but they appear in API responses, so they are not secret.
*Fix:* pending-membership state and an OWNER approval endpoint, or invitation tokens with expiry.

**B-3. Random `SECRET_KEY` fallback.**
`auth.py:16–22` generates a per-process key when the env var is missing and only logs a warning. Multi-worker deployments will reject each other's tokens; a single-worker deployment silently logs everyone out on restart.
*Fix:* refuse to start when `ENV=production` and `SECRET_KEY` is unset or shorter than 32 bytes.

### Medium

**B-4. JWT passed in WebSocket query string.**
`/api/ws/projects/{id}?token=…` (`main.py:2583`). Query strings land in proxy and nginx access logs and browser history.
*Fix:* first-message auth or `Sec-WebSocket-Protocol`.

**B-5. Tokens stored in `localStorage`.**
`lib/api.ts:32` reads the JWT from `localStorage`. Any XSS sink in the SPA exposes the token for 8 hours with no revocation.
*Fix:* short-lived access token plus refresh token in an httpOnly, SameSite cookie; add logout-all that bumps a per-user token version.

**B-6. Hard deletes bypass soft-delete and leave no trace.**
`db.delete(...)` is used for tasks (`main.py:854`), PO items (`970`), POs (`1083`), designs (`1191`), alternatives (`1258`), risks (`1965`), and sensors (`2107`). This contradicts the archive-only convention in CLAUDE.md and the audit trail requirement.
*Fix:* soft-delete columns plus audit log entries for these entities.

**B-7. Frontend pages show fake data as if it were real.**
Eight pages make no API calls (`DigitalTwinPage`, `DrawingsPage`, `DroneSurveyPage`, `FeasibilityPage`, `ProcurementPage`, `QRSignsPage`, `ReportsPage`, `Viewer3DPage`), and about 18 components hold hardcoded arrays. A user cannot tell mock numbers from project numbers. For an estimating tool this is a correctness risk, not only a polish issue.
*Fix:* either wire to the API or label the view "Sample data" in the UI until it is wired.

### Low

**B-8. Bare `except:` swallows errors.** `scheduling.py:202` hides failures in the Monte Carlo loop, so the risk profile silently reports fewer runs than requested. Catch specific exceptions and count failures.

**B-9. Broad `except Exception` in WebSocket auth.** `main.py:2601` masks programming errors as 401s. Narrow to `JWTError`.

**B-10. Security headers and middleware docs drift.** CLAUDE.md says `SecurityHeadersMiddleware` lives in `backend/middleware/`; it is defined in `main.py:68`. The documented middleware order also differs from the code (`main.py:104–108`).

**B-11. Upload extension check is a blocklist.** `BLOCKED_EXTENSIONS` (`main.py:2330`) misses `.html`, `.svg`, `.htm`, `.xhtml`, `.php`, `.py`, `.sh`, `.reg`, `.lnk`. The MIME allowlist does not include `text/html` or `image/svg+xml`, but the browser-supplied `content_type` is trusted, so a file uploaded with a spoofed MIME type passes. Today there is **no download route** (only `GET`/`POST` on `/api/projects/{id}/attachments`, lines 2286 and 2304), so the stored file is not served. The risk becomes live the moment a download or preview endpoint is added, and combined with B-5 it would be a stored-XSS path.
*Fix:* allowlist extensions to match the MIME allowlist; detect MIME from content, not the header; always serve with `Content-Disposition: attachment`.

**B-12. Test artifacts are committed.** `backend/uploads/attachments/*.txt`, `backend/.coverage`, and two `.claude/worktrees/*` gitlinks are tracked. Running the test suite modifies `backend/.coverage` and writes new uploads into the repo.
*Fix:* untrack, add to `.gitignore`, and point the test upload directory at a temp dir.

---

## 3. TODO and Documentation Drift

| Item | Where | Issue |
|------|-------|-------|
| Email/push notifications | `IMPLEMENTATION_TODO.md` Phase 14 | Checked done; `TODO.md` says missing. Code has in-app only. |
| Roadmap | `README.md` "Innovative Roadmap" | Lists PWA, QR signs, drone import as future. `sw.js`, `QRSignsPage`, `DroneSurveyPage` exist. |
| Frontend hardcoded data | `TODO.md` High priority | Still open; scope is larger than listed (see B-7). |
| Error/loading states | `TODO.md` High priority | Still open for most pages. |
| i18n | `TODO.md` Medium | Open. Decide: wire it or remove it. |
| Phase 12/13 checkboxes | `IMPLEMENTATION_TODO.md` | "Accessibility compliance (WCAG)" is ticked, but no a11y tests exist. Mark as partial. |
| Stale checklist items | `IMPLEMENTATION_TODO.md` | "PDF export engine (placeholder…)" is ticked done in Phase 7. Confirm whether it is real or placeholder. |
| Two checklists | root | `IMPLEMENTATION_TODO.md` and `TODO.md` overlap. Keep one open-items list and link to the other. |
| Duplicate run guide | `Notes.txt` vs README | Near-identical setup steps in two places. Delete `Notes.txt` or move it to docs. |

---

## 4. Missing Features (ranked by user impact)

1. **Role-based permission enforcement** (B-1). Blocks any real team rollout.
2. **Email and digest notifications.** Engineers miss @mentions and approvals when not logged in.
3. **Invitation and onboarding flow for teams.** Currently: register yourself, or join by UUID (B-2).
4. **Project templates.** New projects start empty. See §7.
5. **Bulk import** for materials, BOQ line items, and schedule tasks from CSV/Excel. Most real estimates start in a spreadsheet.
6. **Client read-only access** with expiring share links, scoped to one project.
7. **Attachment download and preview.** Uploads work, but no route returns a stored file, so users cannot open what they attached. This is a functional gap the checklist does not show (Phase 15 marks "file attachment system" done). Add a download route with the safeguards in B-11.
8. **Backup and restore** from the UI (project archive import/export exists; whole-org backup does not).
8. **Typed API client** generated from OpenAPI, so front-end types cannot drift from routes.
9. **Offline queue** for field annotations (service worker exists; no data layer).
10. **Approval audit for estimates and reports** beyond the current report status field.

---

## 5. Innovative Opportunities

These build on what already exists:

- **MCP server for the platform.** Expose projects, estimates, and schedule as tools to Claude and other agents. Engineers can ask "what changes if the concrete rate rises 8%?" and get an answer grounded in their data. This fits the existing AI assistant and would make the platform usable from any MCP-capable client.
- **Estimate what-if with live diff.** The version diff viewer already exists. Attach it to estimates and schedules: every change shows the cost and finish-date delta in one panel.
- **Anomaly-aware estimating.** `anomaly.py` already flags cost outliers. Surface flags inline in the estimator as the user types, with the historical rate and its source.
- **Photo-to-defect capture.** Field photo → geotagged defect record (uses existing PostGIS fields and attachments) → auto-assigned to a trade → appears on the schedule as a rectification task.
- **Voice-to-site-diary.** Short voice note on a phone → transcript → diary entry linked to the project and date. Uses the AI engine already present.
- **Carbon-aware design choice.** The design comparison already scores carbon. Add a "greenest option that passes compliance" selector.
- **Public project status page.** Read-only, branded, auto-updating status page for a project (for councils or neighbours). Built on existing read endpoints with a signed URL.
- **Webhooks and integration events.** Emit `project.updated`, `po.issued`, `risk.escalated` to external systems. Opens Zapier/Make/n8n integrations without custom code per customer.

---

## 6. Usability Improvements

- **Make the empty states do work.** Every `EmptyState` should offer one primary action and a link to a sample project.
- **Consistent states on every page.** Loading, error with Retry, empty, data (design.spec §6.2). Only two pages do this today.
- **Confirm destructive actions** consistently; show what will be archived or deleted.
- **Undo for archive.** Archive should show an "Undo" toast for 10 seconds.
- **Units and currency in one place.** Set once in Settings; show the code next to every money value.
- **Search that finds everything.** GlobalSearch should cover projects, drawings, POs, and reports, not only navigation targets.
- **Mobile pass on the top 5 field screens:** project list, site sign QR, drawing viewer (read), photo upload, daily diary.
- **Keyboard and screen-reader pass** on the drawing and 3D views (text alternative per design.spec §6.5).
- **Dashboard honesty.** Charts currently use fixed sample data. Until wired, add a "Sample data" badge (B-7).

---

## 7. Adoption: Examples and Templates

The fastest way to adoption is to let a new user reach a useful screen in under five minutes with real-looking data. Proposed:

### 7.1 One-command demo
- `make demo` (or `npm run demo`): starts Postgres via docker-compose, runs migrations, runs `seed.py`, and prints a login. `seed.py` already exists; wire it to a single entry point.
- Add a **Demo organisation** badge in the UI so people know the data is not real.

### 7.2 Project templates (starter kits)
Ship as JSON in `templates/projects/` and load from the "New project" dialog:

| Template | Contents |
|----------|----------|
| Road upgrade (1 km) | Feasibility checklist, traffic assumptions, WBS, typical materials (asphalt, base course, drainage), 20-task schedule |
| Bridge replacement | Geotech checks, pier design alternatives, procurement tender package, compliance checklist |
| Stormwater pipe run | Hydrology inputs, pipe material options, trench and bedding quantities |
| Subdivision (20 lots) | Utilities relocation, earthworks, staged schedule, lot-level cost estimate |
| Water main renewal | Pressure checks, valve schedule, shutdown plan, notice templates |

Each template should include the sample data needed to show a full estimate and schedule.

### 7.3 Import templates (CSV/XLSX)
- `templates/import/materials.csv`, `boq.csv`, `schedule.csv` with header row, example rows, and a short README on each column.
- Downloadable from the import dialog so users can prepare data in Excel first.

### 7.4 Developer examples
- **Postman / Bruno collection** covering auth, projects, estimates, and WebSocket.
- **Python client example** (`examples/python/`) that logs in, creates a project, uploads a DXF, and prints the estimate.
- **WebSocket example** (`examples/ws/`) showing presence and comment events.
- **Webhook receiver example** once webhooks exist.

### 7.5 Guides
- "Your first estimate in 10 minutes" (screenshots from the demo data).
- "Migrating from a spreadsheet estimate": column mapping and common pitfalls.
- "Deploying on a small VPS" consolidated from `docs/DEPLOYMENT_RUNBOOK.md`.
- A 3-minute video walkthrough, linked from the README.

### 7.6 README changes
- Put the demo command above "Prerequisites".
- Add a "Who this is for" section with one persona-led path each (PM, QS, Surveyor).
- Replace the feature table with a screenshot strip of 4 screens.

---

## 8. Automation Suggestions

| Area | Suggestion |
|------|-----------|
| CI | Add frontend unit tests (Vitest) and a coverage gate (backend ≥ 80% on routes). |
| CI | Run `alembic check` so models and migrations cannot drift. |
| CI | Run `npm run lint` and `npm run build` on PRs — both are in the workflow; confirm they pass on a clean checkout. |
| CI | Add `pip-audit` and `npm audit --omit=dev` as non-blocking, then blocking for high severity. |
| CI | Add a Playwright smoke test for the 5 core journeys (design.spec §9). |
| Deps | Dependabot or Renovate, grouped weekly. |
| Types | Generate the TypeScript client from `/openapi.json` in CI; fail the build on drift. |
| Hooks | pre-commit: ruff (Python), eslint (TS), block committed `.env` and `uploads/`. |
| Release | Conventional commits → auto-generated CHANGELOG entries. |
| Docs | Generate the endpoint reference from OpenAPI; stop hand-maintaining route lists. |
| Repo | Untrack `.claude/worktrees`, `backend/uploads`, `.coverage` (B-12). |
| Ops | Readiness probe checking DB; scheduled backup job with restore test. |

---

## 9. Suggested Order of Work

1. **Security, this sprint:** B-1 (roles), B-2 (join control), B-3 (secret), B-11 (upload allowlist).
2. **Trust in the data:** B-7 (fake data labelled or wired), B-6 (soft deletes with audit).
3. **Hygiene:** B-12, §3 doc drift, B-10.
4. **Adoption:** §7.1 demo command and §7.2 two templates (road, bridge).
5. **Automation:** §8 CI items, OpenAPI client generation.
6. **Features:** §4 items 2 and 5, then §5 MCP server as a differentiator.

---

## 10. What I Did Not Verify

- Frontend lint and build: `node_modules` is not installed, so `npm run lint` could not run.
- Email delivery, push notifications, and the LLM provider paths: no live credentials were used.
- Load and performance targets in design.spec §9: not measured.
- PostGIS-dependent code paths: tests run on SQLite, which cannot exercise geography columns.
