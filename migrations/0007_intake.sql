-- Magpie migration 0007_intake.sql
-- Forward-only. Typed intake records, profiles, dedup and rescan.

ALTER TABLE identities ADD COLUMN record_type TEXT NOT NULL DEFAULT 'person';
ALTER TABLE identities ADD COLUMN profile TEXT NOT NULL DEFAULT '{}';
CREATE INDEX identities_record_type ON identities(record_type, updated_at DESC);

ALTER TABLE searches ADD COLUMN payload TEXT NOT NULL DEFAULT '{}';
ALTER TABLE searches ADD COLUMN fingerprint TEXT;
CREATE INDEX searches_fingerprint ON searches(selector_type, fingerprint);
CREATE INDEX searches_selector ON searches(selector_type, normalized);

CREATE INDEX identity_photos_sha ON identity_photos(sha256);
