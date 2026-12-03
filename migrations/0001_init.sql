-- Magpie migration 0001_init.sql
-- Forward-only. See IMPLEMENTATION.md for the authoritative schema notes.
-- Connection pragmas (WAL, foreign_keys, busy_timeout, synchronous) are applied per
-- connection by magpie-db::pool::connect; they cannot run inside the migration transaction.


CREATE TABLE users (
  id                  TEXT PRIMARY KEY,
  username            TEXT NOT NULL UNIQUE COLLATE NOCASE,
  display_name        TEXT,
  role                TEXT NOT NULL DEFAULT 'admin' CHECK (role IN ('admin','member')),
  password_hash       TEXT NOT NULL,     -- Argon2id PHC string, parameters in §11.2
  password_updated_at INTEGER NOT NULL,
  mfa_required        INTEGER NOT NULL DEFAULT 0 CHECK (mfa_required IN (0,1)),
  failed_logins       INTEGER NOT NULL DEFAULT 0,
  locked_until        INTEGER,
  last_login_at       INTEGER,
  last_login_ip       TEXT,
  disabled_at         INTEGER,
  created_at          INTEGER NOT NULL
);

-- Session rows themselves belong to tower-sessions (table `tower_sessions`, created by the
-- store's idempotent migrate() at boot). This table is the UI's session list and revoke index;
-- deleting a row here MUST be paired with store.delete(session_id).
CREATE TABLE session_meta (
  id           TEXT PRIMARY KEY,        -- tower-sessions session id
  user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at   INTEGER NOT NULL,
  auth_at      INTEGER NOT NULL,        -- last full authentication; step-up checks use this
  last_seen_at INTEGER NOT NULL,
  expires_at   INTEGER NOT NULL,
  ip           TEXT,
  user_agent   TEXT,
  auth_method  TEXT NOT NULL DEFAULT 'password' CHECK (auth_method IN ('password','password_totp','passkey','recovery_code')),
  revoked_at   INTEGER
);
CREATE INDEX session_meta_user ON session_meta(user_id, last_seen_at DESC);
CREATE INDEX session_meta_expires ON session_meta(expires_at);

CREATE TABLE settings (
  key        TEXT PRIMARY KEY,
  value      TEXT NOT NULL,             -- JSON
  updated_at INTEGER NOT NULL
);

CREATE TABLE modules (
  id            TEXT PRIMARY KEY,
  kind          TEXT NOT NULL CHECK (kind IN ('native','cli','service','link')),
  enabled       INTEGER NOT NULL DEFAULT 0,
  state         TEXT NOT NULL CHECK (state IN ('builtin','not_installed','installing','ready','broken','degraded')),
  version       TEXT,
  pinned_commit TEXT,
  install_path  TEXT,
  size_bytes    INTEGER,
  installed_at  INTEGER,
  last_error    TEXT,
  updated_at    INTEGER NOT NULL
);

CREATE TABLE jobs (
  id          TEXT PRIMARY KEY,
  kind        TEXT NOT NULL CHECK (kind IN ('install','update','uninstall','smoke','watcher')),
  module_id   TEXT REFERENCES modules(id) ON DELETE CASCADE,
  status      TEXT NOT NULL CHECK (status IN ('queued','running','succeeded','failed','cancelled')),
  priority    INTEGER NOT NULL DEFAULT 100,
  attempts    INTEGER NOT NULL DEFAULT 0,
  progress    INTEGER NOT NULL DEFAULT 0,  -- 0..100
  log_path    TEXT,
  error       TEXT,
  created_at  INTEGER NOT NULL,
  started_at  INTEGER,
  finished_at INTEGER
);
CREATE INDEX jobs_queue ON jobs(status, priority, created_at);

CREATE TABLE cases (
  id          TEXT PRIMARY KEY,
  title       TEXT NOT NULL,
  summary     TEXT,
  status      TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','closed','archived')),
  created_at  INTEGER NOT NULL,
  updated_at  INTEGER NOT NULL
);

CREATE TABLE selectors (
  id          TEXT PRIMARY KEY,
  case_id     TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  type        TEXT NOT NULL,
  value       TEXT NOT NULL,            -- normalized
  raw_value   TEXT NOT NULL,            -- as entered
  label       TEXT,
  created_at  INTEGER NOT NULL,
  UNIQUE (case_id, type, value)
);
CREATE INDEX selectors_value ON selectors(type, value);

CREATE TABLE runs (
  id           TEXT PRIMARY KEY,
  case_id      TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  selector_id  TEXT NOT NULL REFERENCES selectors(id) ON DELETE CASCADE,
  module_id    TEXT NOT NULL,
  module_ver   TEXT,
  status       TEXT NOT NULL CHECK (status IN ('queued','running','succeeded','failed','timeout','cancelled','interrupted')),
  exit_code    INTEGER,
  pid          INTEGER,
  params       TEXT,                    -- JSON: extra module options
  started_at   INTEGER,
  finished_at  INTEGER,
  duration_ms  INTEGER,
  obs_count    INTEGER NOT NULL DEFAULT 0,
  error        TEXT,
  raw_path     TEXT,
  raw_sha256   TEXT,
  created_by   TEXT REFERENCES users(id)
);
CREATE INDEX runs_case ON runs(case_id, started_at DESC);
CREATE INDEX runs_status ON runs(status);

CREATE TABLE run_events (
  run_id     TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  seq        INTEGER NOT NULL,
  ts         INTEGER NOT NULL,
  event      TEXT NOT NULL,             -- log | status | observation | done | error
  data       TEXT NOT NULL,             -- JSON
  PRIMARY KEY (run_id, seq)
) WITHOUT ROWID;

CREATE TABLE observations (
  id           TEXT PRIMARY KEY,
  run_id       TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  case_id      TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  module_id    TEXT NOT NULL,
  kind         TEXT NOT NULL,
  value        TEXT NOT NULL,
  label        TEXT,
  confidence   REAL NOT NULL DEFAULT 1.0,
  source_url   TEXT,
  observed_at  INTEGER NOT NULL,
  raw_ref      TEXT,
  attributes   TEXT NOT NULL DEFAULT '{}',  -- JSON
  UNIQUE (run_id, kind, value)
);
CREATE INDEX observations_case ON observations(case_id, kind, observed_at DESC);
CREATE INDEX observations_value ON observations(value);

CREATE TABLE entities (
  id        TEXT PRIMARY KEY,
  case_id   TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  type      TEXT NOT NULL,
  value     TEXT NOT NULL,
  first_seen INTEGER NOT NULL,
  last_seen  INTEGER NOT NULL,
  UNIQUE (case_id, type, value)
);
CREATE INDEX entities_value ON entities(value);

CREATE TABLE edges (
  id       TEXT PRIMARY KEY,
  case_id  TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  src_id   TEXT NOT NULL REFERENCES entities(id) ON DELETE CASCADE,
  dst_id   TEXT NOT NULL REFERENCES entities(id) ON DELETE CASCADE,
  relation TEXT NOT NULL,
  source   TEXT,                       -- module id
  run_id   TEXT REFERENCES runs(id) ON DELETE SET NULL,
  weight   REAL NOT NULL DEFAULT 1.0,
  UNIQUE (case_id, src_id, dst_id, relation)
);
CREATE INDEX edges_src ON edges(src_id);
CREATE INDEX edges_dst ON edges(dst_id);

CREATE TABLE notes (
  id         TEXT PRIMARY KEY,
  case_id    TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  body       TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE evidence (
  id          TEXT PRIMARY KEY,
  case_id     TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  run_id      TEXT REFERENCES runs(id) ON DELETE SET NULL,
  filename    TEXT NOT NULL,
  media_type  TEXT NOT NULL,
  size_bytes  INTEGER NOT NULL,
  sha256      TEXT NOT NULL,
  source_url  TEXT,
  captured_at INTEGER NOT NULL,
  storage_key TEXT NOT NULL UNIQUE,     -- evidence/<sha256[0:2]>/<sha256>
  meta        TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE tags (
  id    TEXT PRIMARY KEY,
  name  TEXT NOT NULL UNIQUE COLLATE NOCASE,
  color TEXT
);
CREATE TABLE taggings (
  tag_id   TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  target_kind TEXT NOT NULL CHECK (target_kind IN ('case','run','observation','entity','note')),
  target_id   TEXT NOT NULL,
  PRIMARY KEY (tag_id, target_kind, target_id)
);

CREATE TABLE audit_log (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  ts         INTEGER NOT NULL,
  user_id    TEXT,
  action     TEXT NOT NULL,
  target     TEXT,
  ip         TEXT,
  meta       TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX audit_ts ON audit_log(ts DESC);

CREATE TABLE http_cache (
  key        TEXT PRIMARY KEY,          -- sha256(method + url + body)
  status     INTEGER NOT NULL,
  headers    TEXT NOT NULL,
  body       BLOB NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);

CREATE TABLE services (
  module_id   TEXT PRIMARY KEY REFERENCES modules(id) ON DELETE CASCADE,
  port        INTEGER NOT NULL UNIQUE,
  pid         INTEGER,
  status      TEXT NOT NULL DEFAULT 'stopped',
  subpath     INTEGER NOT NULL DEFAULT 1,
  last_start  INTEGER,
  last_error  TEXT
);

CREATE TABLE secret_values (
  name       TEXT PRIMARY KEY,
  ciphertext BLOB NOT NULL,
  nonce      BLOB NOT NULL,
  created_at INTEGER NOT NULL
);


-- Full-text search indexes (plan §8.5).
CREATE VIRTUAL TABLE observations_fts USING fts5(
  value, label, attributes_text,
  content='observations', content_rowid='rowid',
  tokenize='unicode61 remove_diacritics 2'
);

CREATE TRIGGER observations_ai AFTER INSERT ON observations BEGIN
  INSERT INTO observations_fts(rowid, value, label, attributes_text)
  VALUES (new.rowid, new.value, new.label, new.attributes);
END;
CREATE TRIGGER observations_ad AFTER DELETE ON observations BEGIN
  INSERT INTO observations_fts(observations_fts, rowid, value, label, attributes_text)
  VALUES ('delete', old.rowid, old.value, old.label, old.attributes);
END;
CREATE TRIGGER observations_au AFTER UPDATE ON observations BEGIN
  INSERT INTO observations_fts(observations_fts, rowid, value, label, attributes_text)
  VALUES ('delete', old.rowid, old.value, old.label, old.attributes);
  INSERT INTO observations_fts(rowid, value, label, attributes_text)
  VALUES (new.rowid, new.value, new.label, new.attributes);
END;
