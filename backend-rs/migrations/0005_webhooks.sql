-- Outbound webhooks. Each subscription names a https URL and the events it wants. The signing
-- secret is stored, because each delivery is signed with it. Subscriptions are revoked, not deleted.
CREATE TABLE IF NOT EXISTS webhooks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation_id UUID,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    url VARCHAR(500) NOT NULL,
    events TEXT[] NOT NULL,
    secret VARCHAR(128) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    revoked_at TIMESTAMPTZ
);
CREATE INDEX IF NOT EXISTS webhooks_org_idx ON webhooks (organisation_id);
