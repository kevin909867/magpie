-- Magpie migration 0002_subjects.sql
-- Forward-only. See IMPLEMENTATION.md for the authoritative schema notes.

CREATE TABLE subjects (
  id           TEXT PRIMARY KEY,
  case_id      TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  display_name TEXT,
  kind         TEXT NOT NULL DEFAULT 'person' CHECK (kind IN ('person','organization','unknown')),
  status       TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','merged','archived')),
  merged_into  TEXT REFERENCES subjects(id) ON DELETE SET NULL,
  confidence   REAL NOT NULL DEFAULT 1.0,
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL
);
CREATE INDEX subjects_case ON subjects(case_id);

CREATE TABLE subject_seeds (
  subject_id  TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  selector_id TEXT NOT NULL REFERENCES selectors(id) ON DELETE CASCADE,
  role        TEXT NOT NULL DEFAULT 'supporting' CHECK (role IN ('primary','supporting')),
  origin      TEXT NOT NULL CHECK (origin IN ('user','derived')),
  confidence  REAL NOT NULL DEFAULT 1.0,
  created_at  INTEGER NOT NULL,
  PRIMARY KEY (subject_id, selector_id)
);

CREATE TABLE claims (
  id            TEXT PRIMARY KEY,
  subject_id    TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  kind          TEXT NOT NULL,   -- name | alias | email | phone | address | account | employer | dob | photo
  value         TEXT NOT NULL,
  normalized    TEXT NOT NULL,
  confidence    REAL NOT NULL,
  status        TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('proposed','confirmed','rejected')),
  source_run_id TEXT REFERENCES runs(id) ON DELETE SET NULL,
  source_url    TEXT,
  first_seen    INTEGER NOT NULL,
  last_seen     INTEGER NOT NULL,
  attributes    TEXT NOT NULL DEFAULT '{}',
  UNIQUE (subject_id, kind, normalized)
);
CREATE INDEX claims_subject ON claims(subject_id, kind);

CREATE TABLE matches (
  id         TEXT PRIMARY KEY,
  case_id    TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  left_kind  TEXT NOT NULL,
  left_id    TEXT NOT NULL,
  right_kind TEXT NOT NULL,
  right_id   TEXT NOT NULL,
  score      REAL NOT NULL,
  status     TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('proposed','accepted','rejected','auto')),
  weights_version TEXT NOT NULL DEFAULT 'v1',
  reasons    TEXT NOT NULL,      -- JSON array of {signal, points, detail}
  created_at INTEGER NOT NULL,
  reviewed_by TEXT REFERENCES users(id),
  reviewed_at INTEGER,
  UNIQUE (subject_id, left_kind, left_id, right_kind, right_id)
);
CREATE INDEX matches_subject ON matches(subject_id, status, score DESC);

CREATE TABLE campaigns (
  id          TEXT PRIMARY KEY,
  case_id     TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  subject_id  TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  mode        TEXT NOT NULL CHECK (mode IN ('guided','auto','deep')),
  status      TEXT NOT NULL CHECK (status IN ('planned','running','paused','succeeded','budget_exhausted','cancelled','failed')),
  budget      TEXT NOT NULL,             -- JSON: runs, seconds, depth, domain_rps, derived
  used        TEXT NOT NULL DEFAULT '{}',
  depth       INTEGER NOT NULL DEFAULT 2,
  created_at  INTEGER NOT NULL,
  started_at  INTEGER,
  finished_at INTEGER,
  created_by  TEXT REFERENCES users(id)
);

CREATE TABLE campaign_tasks (
  id          TEXT PRIMARY KEY,
  campaign_id TEXT NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
  wave        INTEGER NOT NULL,
  module_id   TEXT NOT NULL,
  selector_id TEXT NOT NULL REFERENCES selectors(id) ON DELETE CASCADE,
  run_id      TEXT REFERENCES runs(id) ON DELETE SET NULL,
  status      TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned','queued','running','done','skipped','failed')),
  priority    REAL NOT NULL DEFAULT 0,
  reason      TEXT,                      -- planner justification, shown in UI
  UNIQUE (campaign_id, module_id, selector_id)
);
CREATE INDEX campaign_tasks_queue ON campaign_tasks(campaign_id, status, wave, priority DESC);

-- lineage: every campaign task becomes a normal run, executed by the shared worker pool
ALTER TABLE runs ADD COLUMN campaign_id TEXT REFERENCES campaigns(id) ON DELETE SET NULL;
CREATE INDEX runs_campaign ON runs(campaign_id, started_at DESC);

-- one canonical claim, many pieces of evidence
CREATE TABLE claim_sources (
  claim_id   TEXT NOT NULL REFERENCES claims(id) ON DELETE CASCADE,
  run_id     TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  source_url TEXT NOT NULL DEFAULT '',
  confidence REAL NOT NULL,
  seen_at    INTEGER NOT NULL,
  PRIMARY KEY (claim_id, run_id, source_url)
);
