-- Magpie migration 0003_identities.sql
-- Forward-only. See IMPLEMENTATION.md for the authoritative schema notes.

CREATE TABLE identities (
  id           TEXT PRIMARY KEY,
  display_name TEXT,
  kind         TEXT NOT NULL DEFAULT 'person' CHECK (kind IN ('person','organization','unknown')),
  status       TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','archived','merged')),
  merged_into  TEXT REFERENCES identities(id) ON DELETE SET NULL,
  notes        TEXT NOT NULL DEFAULT '',
  tags         TEXT NOT NULL DEFAULT '[]',
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL,
  last_scan_at INTEGER,
  scan_seq     INTEGER NOT NULL DEFAULT 0,
  created_by   TEXT REFERENCES users(id)
);
CREATE INDEX identities_status ON identities(status, updated_at DESC);
CREATE INDEX identities_name ON identities(display_name COLLATE NOCASE);

CREATE TABLE identity_identifiers (
  id             TEXT PRIMARY KEY,
  identity_id    TEXT NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
  kind           TEXT NOT NULL CHECK (kind IN ('name','alias','email','phone','username','account_url','address','dob','organization','domain','pgp_key','crypto_address')),
  namespace      TEXT NOT NULL DEFAULT '',
  value          TEXT NOT NULL,
  normalized     TEXT NOT NULL,
  normalizer_ver TEXT NOT NULL DEFAULT 'v1',
  status         TEXT NOT NULL DEFAULT 'unverified' CHECK (status IN ('unverified','confirmed','rejected')),
  origin         TEXT NOT NULL CHECK (origin IN ('user','derived','imported')),
  confidence     REAL NOT NULL DEFAULT 1.0,
  first_seen     INTEGER NOT NULL,
  last_seen      INTEGER NOT NULL,
  expires_at     INTEGER,
  attributes     TEXT NOT NULL DEFAULT '{}',
  UNIQUE (identity_id, kind, namespace, normalized)
);
CREATE INDEX identity_identifiers_identity ON identity_identifiers(identity_id, kind, status);
CREATE INDEX identity_identifiers_lookup ON identity_identifiers(kind, normalized);
CREATE UNIQUE INDEX identity_identifiers_strong
  ON identity_identifiers(kind, normalized)
  WHERE kind IN ('email','phone','pgp_key','crypto_address') AND status != 'rejected';

CREATE TABLE identity_photos (
  id                 TEXT PRIMARY KEY,
  identity_id        TEXT NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
  sha256             TEXT NOT NULL,
  storage_key        TEXT NOT NULL,
  media_type         TEXT NOT NULL,
  size_bytes         INTEGER NOT NULL,
  width              INTEGER,
  height             INTEGER,
  phash              TEXT,
  caption            TEXT NOT NULL DEFAULT '',
  source             TEXT NOT NULL DEFAULT 'upload' CHECK (source IN ('upload','url','module','import')),
  source_url         TEXT,
  face_search_opt_in INTEGER NOT NULL DEFAULT 0 CHECK (face_search_opt_in IN (0,1)),
  face_search_at     INTEGER,
  status             TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','rejected')),
  created_at         INTEGER NOT NULL,
  created_by         TEXT REFERENCES users(id),
  UNIQUE (identity_id, sha256)
);
CREATE INDEX identity_photos_identity ON identity_photos(identity_id, created_at DESC);

CREATE TABLE identity_events (
  id          TEXT PRIMARY KEY,
  identity_id TEXT NOT NULL REFERENCES identities(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL CHECK (kind IN ('created','identifier_added','identifier_confirmed','identifier_rejected','identifier_removed','photo_added','photo_removed','search_linked','scan_started','scan_finished','merged','split','archived','restored','exported')),
  actor_id    TEXT REFERENCES users(id),
  detail      TEXT NOT NULL DEFAULT '{}',
  created_at  INTEGER NOT NULL
);
CREATE INDEX identity_events_identity ON identity_events(identity_id, created_at DESC);

CREATE TABLE searches (
  id               TEXT PRIMARY KEY,
  identity_id      TEXT REFERENCES identities(id) ON DELETE SET NULL,
  case_id          TEXT REFERENCES cases(id) ON DELETE SET NULL,
  subject_id       TEXT REFERENCES subjects(id) ON DELETE SET NULL,
  campaign_id      TEXT REFERENCES campaigns(id) ON DELETE SET NULL,
  run_id           TEXT REFERENCES runs(id) ON DELETE SET NULL,
  photo_id         TEXT REFERENCES identity_photos(id) ON DELETE SET NULL,
  parent_search_id TEXT REFERENCES searches(id) ON DELETE SET NULL,
  kind             TEXT NOT NULL CHECK (kind IN ('intake','quick','module','campaign_task','link','reverse_image','rescan','import')),
  selector_type    TEXT NOT NULL,
  raw_query        TEXT NOT NULL,
  normalized       TEXT NOT NULL,
  module_id        TEXT,
  provider_id      TEXT,                -- winning provider when the search was federated
  source_page      TEXT NOT NULL,
  status           TEXT NOT NULL DEFAULT 'recorded' CHECK (status IN ('recorded','queued','running','succeeded','failed','partial','opened','skipped')),
  result_count     INTEGER,
  attributes       TEXT NOT NULL DEFAULT '{}',
  created_at       INTEGER NOT NULL,
  created_by       TEXT REFERENCES users(id)
);
CREATE INDEX searches_identity ON searches(identity_id, created_at DESC);
CREATE INDEX searches_lookup ON searches(selector_type, normalized);
CREATE INDEX searches_provider ON searches(provider_id, created_at DESC);
CREATE INDEX searches_case ON searches(case_id, created_at DESC);
CREATE INDEX searches_campaign ON searches(campaign_id, created_at DESC);
CREATE UNIQUE INDEX searches_run ON searches(run_id) WHERE run_id IS NOT NULL;

CREATE TABLE search_links (
  id             TEXT PRIMARY KEY,
  from_search_id TEXT NOT NULL REFERENCES searches(id) ON DELETE CASCADE,
  to_search_id   TEXT NOT NULL REFERENCES searches(id) ON DELETE CASCADE,
  relation       TEXT NOT NULL CHECK (relation IN ('derived_from','same_identifier','rescan_of','manual')),
  confidence     REAL NOT NULL DEFAULT 1.0,
  created_at     INTEGER NOT NULL,
  created_by     TEXT REFERENCES users(id),
  UNIQUE (from_search_id, to_search_id, relation),
  CHECK (from_search_id <> to_search_id)
);
CREATE INDEX search_links_to ON search_links(to_search_id);

ALTER TABLE subjects ADD COLUMN identity_id TEXT REFERENCES identities(id) ON DELETE SET NULL;
CREATE INDEX subjects_identity ON subjects(identity_id);
CREATE UNIQUE INDEX subjects_case_identity ON subjects(case_id, identity_id) WHERE identity_id IS NOT NULL;

ALTER TABLE campaigns ADD COLUMN identity_id TEXT REFERENCES identities(id) ON DELETE SET NULL;
ALTER TABLE campaigns ADD COLUMN trigger TEXT NOT NULL DEFAULT 'initial' CHECK (trigger IN ('initial','manual_rescan','scheduled_rescan','derived'));
ALTER TABLE campaigns ADD COLUMN scan_scope TEXT NOT NULL DEFAULT 'incremental' CHECK (scan_scope IN ('incremental','refresh','full'));
ALTER TABLE campaigns ADD COLUMN previous_campaign_id TEXT REFERENCES campaigns(id) ON DELETE SET NULL;
ALTER TABLE campaigns ADD COLUMN scan_delta TEXT NOT NULL DEFAULT '{}';
CREATE INDEX campaigns_identity ON campaigns(identity_id, created_at DESC);
