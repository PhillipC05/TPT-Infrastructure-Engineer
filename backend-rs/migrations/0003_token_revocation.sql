-- Each password change bumps token_version. A token carries the version it was issued at and
-- is refused once the user's version moves on (see auth::ensure_not_revoked).
ALTER TABLE users ADD COLUMN IF NOT EXISTS token_version INTEGER NOT NULL DEFAULT 0;
