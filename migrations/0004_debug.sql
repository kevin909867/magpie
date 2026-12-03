-- Magpie migration 0004_debug.sql
-- Forward-only. See IMPLEMENTATION.md for the authoritative schema notes.

-- migration 0004_debug.sql
CREATE TABLE debug_captures (
  run_id     TEXT PRIMARY KEY REFERENCES runs(id) ON DELETE CASCADE,
  path       TEXT NOT NULL,
  bytes      INTEGER NOT NULL,
  sha256     TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);
