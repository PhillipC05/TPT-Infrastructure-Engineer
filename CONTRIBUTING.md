# Contributing to TPT Infrastructure Engineer

Thank you for your interest in contributing! This project is an end-to-end infrastructure engineering platform.

## Getting Started

1. Fork the repository
2. Clone your fork
3. Follow the setup instructions in `README.md`
4. Create a feature branch: `git checkout -b feature/my-feature`

## Development Workflow

### Backend
```bash
cp .env.example .env   # set SECRET_KEY and DATABASE_URL
cd backend-rs
cargo run              # migrations apply on startup
```

### Frontend
```bash
cd frontend
npm install
npm run dev
```

## Code Standards

### Rust (backend-rs)
- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean before opening a PR (both are CI gates)
- No new dependency without `cargo deny check licenses` passing (no Apache-2.0-only crates)
- Every SQL string is a literal or built only from `*_COLUMNS` constants and wrapped in `AssertSqlSafe`; bind request data, never interpolate it
- Every list endpoint is scoped to the caller's organisation
- Handlers return `ApiResult`; errors go through `ApiError`

### TypeScript/React
- TypeScript strict mode enabled — use proper types
- Use Zustand for state management
- Use react-hook-form + zod for form validation
- Tailwind CSS for styling — no inline styles
- Component files use PascalCase

## Testing

```bash
# Backend unit tests and format/licence checks
cd backend-rs && cargo test && cargo fmt --check && cargo deny check licenses

# HTTP contract suite: start the backend with TESTING=true on a throwaway database, then
# see the 'Running Tests' section of README.md for the TPT_TEST_* variables.

# Load testing
cd tests/load_testing && locust -f locustfile.py
```

## Pull Request Process

1. Ensure all tests pass
2. Add tests for new functionality
3. Update CHANGELOG.md with your changes
4. New schema changes go in a new `backend-rs/migrations/NNNN_*.sql` file; never edit an applied migration
5. Create a PR against the `develop` branch

## Commit Messages

Follow conventional commits:
- `feat:` new feature
- `fix:` bug fix
- `refactor:` code restructuring
- `docs:` documentation changes
- `chore:` tooling, dependencies, CI
- `perf:` performance improvements

## Project Structure

```
tpt-infrastructure-engineer/
├── frontend/          React + TypeScript + Tailwind
├── backend-rs/        Rust (Actix-web + sqlx) backend
├── database/          Reference SQL schema
├── docs/              Documentation
└── tests/             HTTP contract suite
```

## Questions?

Open a GitHub Discussion or issue for any questions.