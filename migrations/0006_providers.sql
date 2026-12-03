-- Magpie migration 0006_providers.sql
-- Forward-only. See IMPLEMENTATION.md for the authoritative schema notes.

CREATE TABLE provider_state (
  provider_id      TEXT PRIMARY KEY,   -- catalog provider id; not a FK, providers are data
  enabled          INTEGER NOT NULL DEFAULT 1,
  consecutive_fail INTEGER NOT NULL DEFAULT 0,
  health           REAL NOT NULL DEFAULT 1.0,
  circuit          TEXT NOT NULL DEFAULT 'closed' CHECK (circuit IN ('closed','open','half_open')),
  open_until       INTEGER,
  last_error_kind  TEXT,
  last_ok_at       INTEGER,
  last_error_at    INTEGER,
  quota_used       INTEGER NOT NULL DEFAULT 0,
  quota_limit      INTEGER,
  quota_window     TEXT CHECK (quota_window IN ('day','month')),
  quota_reset_at   INTEGER,
  updated_at       INTEGER NOT NULL
);

CREATE TABLE search_attempts (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  search_id    TEXT NOT NULL REFERENCES searches(id) ON DELETE CASCADE,
  provider_id  TEXT NOT NULL,
  attempt      INTEGER NOT NULL,
  status       TEXT NOT NULL CHECK (status IN ('ok','empty','auth','quota','rate','timeout','network','parse','blocked','skipped')),
  http_status  INTEGER,
  latency_ms   INTEGER,
  result_count INTEGER,
  error        TEXT,
  ts           INTEGER NOT NULL
);
CREATE INDEX search_attempts_search ON search_attempts(search_id, attempt);
CREATE INDEX search_attempts_provider ON search_attempts(provider_id, ts DESC);
