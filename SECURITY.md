# Security policy

## Reporting a vulnerability

Please do not open a public issue for a security problem. Report it privately through
GitHub's "Report a vulnerability" option on this repository (Security tab, then Advisories).
Include the version or commit, the steps to reproduce, and what an attacker could do.

We aim to acknowledge a report within 5 working days, and to agree a fix and disclosure date
with you. Credit is given in the release notes unless you ask otherwise.

## Supported versions

Only the latest release on `master` receives security fixes. The Python-era 1.0.0 release is not
supported.

## Scope

In scope: the Rust backend (`backend-rs/`), the frontend (`frontend/`), the deployment files
(`docker-compose*.yml`, `deploy/`), and the upload and WebSocket paths.

Out of scope: the preliminary design engines. They are rule-based sizing aids, and their output
is not a structural design. A calculation error there is a correctness bug, reported as an issue
unless it leads to a security impact.

## What the project already enforces

- Every request is scoped to the caller's organisation. A foreign id returns 404.
- Passwords are hashed with bcrypt. Tokens are HS256 and are refused after a password change.
- Inactive accounts cannot sign in or use an existing token.
- Uploads are checked by extension, declared type and content, and downloads are sent with
  `nosniff` as attachments.
- The server refuses to start without `SECRET_KEY`, except in `TESTING=true` mode. The Windows
  exe writes a `.env` with a generated key on its first run instead.

## Operator checklist

- Set `SECRET_KEY` to a random value of at least 32 bytes (`openssl rand -hex 32`).
- Keep `TESTING` unset in production. It switches off every rate limit.
- Set `ALLOWED_HOSTS` and `CORS_ORIGINS` to your real domain.
- Put the server behind TLS (the VPS stack in `deploy/` does this with Caddy).
