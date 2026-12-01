## What and why

<!-- The change, and the problem it solves. Link the TODO.md item or the issue. -->

## How it was checked

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
- [ ] Contract suite run against a disposable database (CLAUDE.md), or a note on why not
- [ ] `npm run lint`, `npm run build`, `npm test` in `frontend/` (if the frontend changed)

## Checklist

- [ ] Every query is scoped to the caller's organisation
- [ ] A new mutating route checks the role, writes an audit row, and has a contract test
- [ ] A new migration is a new file; no applied migration was edited
- [ ] No secret, password or personal data is in the diff or the logs
