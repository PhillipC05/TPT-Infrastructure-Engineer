"""
Shared configuration for the HTTP contract suite.

The suite runs against a live backend (`backend-rs/`), over HTTP, with a real Postgres:

* `TPT_TEST_BASE_URL`     e.g. http://127.0.0.1:8000. The server must run with `TESTING=true`
                          (relaxed rate limits).
* `TPT_TEST_DATABASE_URL` a dedicated, disposable database used by the server. Every table is
                          truncated before each test. Never point this at data you need.
"""
import os

LIVE_BASE_URL = os.getenv("TPT_TEST_BASE_URL", "").rstrip("/")
LIVE_DB_URL = os.getenv("TPT_TEST_DATABASE_URL", "")


def require_live_config() -> None:
    missing = [
        name
        for name, value in (
            ("TPT_TEST_BASE_URL", LIVE_BASE_URL),
            ("TPT_TEST_DATABASE_URL", LIVE_DB_URL),
        )
        if not value
    ]
    if missing:
        raise RuntimeError(
            "The contract suite needs a running backend and a disposable database. "
            f"Set: {', '.join(missing)}. See TODO.md (Phase 21, 'Running the contract suite')."
        )


def sqlalchemy_url(url: str) -> str:
    """Pin the driver to psycopg2, which CI installs.

    SQLAlchemy 2.x maps a bare `postgresql://` to the `psycopg` (v3) driver,
    which is not installed, so every DB-backed test fails at setup.
    """
    for bare in ("postgresql://", "postgres://"):
        if url.startswith(bare):
            return "postgresql+psycopg2://" + url[len(bare):]
    return url


def truncate_db(url: str) -> None:
    from sqlalchemy import create_engine, text

    engine = create_engine(sqlalchemy_url(url))
    try:
        with engine.begin() as conn:
            tables = [
                row[0]
                for row in conn.execute(
                    text(
                        "SELECT tablename FROM pg_tables "
                        "WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations'"
                    )
                )
            ]
            if tables:
                names = ", ".join(f'"{t}"' for t in tables)
                conn.execute(text(f"TRUNCATE {names} RESTART IDENTITY CASCADE"))
    finally:
        engine.dispose()


def make_client():
    import httpx

    require_live_config()
    return httpx.Client(base_url=LIVE_BASE_URL, timeout=30)
