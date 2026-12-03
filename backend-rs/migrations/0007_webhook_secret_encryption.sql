-- Signing secrets are sealed with AES-256-GCM, keyed from SECRET_KEY, and stored in secret_enc.
-- Rows created before sealing keep their plain-text secret in secret, and still deliver.
ALTER TABLE webhooks ADD COLUMN IF NOT EXISTS secret_enc TEXT;
ALTER TABLE webhooks ALTER COLUMN secret SET DEFAULT '';
