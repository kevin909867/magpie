-- Magpie migration 0008_relations.sql
-- Forward-only. Links between saved records, such as a person and their address.

CREATE TABLE identity_links (
  id               TEXT PRIMARY KEY,
  from_identity_id TEXT NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
  to_identity_id   TEXT NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
  relation         TEXT NOT NULL,
  label            TEXT NOT NULL DEFAULT '',
  created_at       INTEGER NOT NULL,
  UNIQUE (from_identity_id, to_identity_id, relation),
  CHECK (from_identity_id <> to_identity_id)
);
CREATE INDEX identity_links_from ON identity_links(from_identity_id);
CREATE INDEX identity_links_to ON identity_links(to_identity_id);

-- Address lookups are weak identifiers: two people can share a house.
CREATE INDEX IF NOT EXISTS identity_identifiers_address
  ON identity_identifiers(kind, normalized);
