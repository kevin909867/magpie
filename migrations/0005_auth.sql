-- Magpie migration 0005_auth.sql
-- Forward-only. See IMPLEMENTATION.md for the authoritative schema notes.

CREATE TABLE user_totp (
  user_id      TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  secret_ct    BLOB NOT NULL,
  secret_nonce BLOB NOT NULL,
  algorithm    TEXT NOT NULL DEFAULT 'SHA1' CHECK (algorithm IN ('SHA1','SHA256')),
  digits       INTEGER NOT NULL DEFAULT 6,
  period       INTEGER NOT NULL DEFAULT 30,
  confirmed_at INTEGER,
  last_step    INTEGER,                -- replay guard: reject any step <= last_step
  created_at   INTEGER NOT NULL
);

CREATE TABLE user_recovery_codes (
  id         TEXT PRIMARY KEY,
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  code_hash  TEXT NOT NULL,            -- Argon2id PHC, single use
  used_at    INTEGER,
  created_at INTEGER NOT NULL
);
CREATE INDEX user_recovery_codes_user ON user_recovery_codes(user_id, used_at);

CREATE TABLE user_passkeys (
  id            TEXT PRIMARY KEY,
  user_id       TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  credential_id BLOB NOT NULL UNIQUE,
  public_key    BLOB NOT NULL,
  counter       INTEGER NOT NULL DEFAULT 0,
  transports    TEXT NOT NULL DEFAULT '[]',
  aaguid        BLOB,
  name          TEXT NOT NULL DEFAULT 'Passkey',
  created_at    INTEGER NOT NULL,
  last_used_at  INTEGER
);

CREATE TABLE webauthn_challenges (
  id          TEXT PRIMARY KEY,
  user_id     TEXT REFERENCES users(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL CHECK (kind IN ('register','authenticate')),
  state       BLOB NOT NULL,           -- webauthn-rs ceremony state
  created_at  INTEGER NOT NULL,
  expires_at  INTEGER NOT NULL,
  consumed_at INTEGER
);
CREATE INDEX webauthn_challenges_expires ON webauthn_challenges(expires_at);

CREATE TABLE login_attempts (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  ts              INTEGER NOT NULL,
  username        TEXT,                -- as submitted, max 255 chars, never silently normalized
  user_id         TEXT REFERENCES users(id) ON DELETE SET NULL,
  ip              TEXT NOT NULL,
  ip_prefix       TEXT NOT NULL,       -- /24 v4 or /48 v6, for spray detection
  outcome         TEXT NOT NULL CHECK (outcome IN ('success','bad_password','unknown_user','locked','mfa_failed','mfa_replayed','rate_limited','disabled')),
  user_agent_hash TEXT,
  request_id      TEXT
);
CREATE INDEX login_attempts_ip ON login_attempts(ip, ts DESC);
CREATE INDEX login_attempts_user ON login_attempts(user_id, ts DESC);
CREATE INDEX login_attempts_prefix ON login_attempts(ip_prefix, ts DESC);

CREATE TABLE auth_events (
  id         TEXT PRIMARY KEY,
  ts         INTEGER NOT NULL,
  user_id    TEXT REFERENCES users(id) ON DELETE SET NULL,
  kind       TEXT NOT NULL CHECK (kind IN ('login','logout','login_failed','locked','unlocked','password_changed','totp_enrolled','totp_disabled','recovery_generated','recovery_used','passkey_added','passkey_removed','session_revoked','setup_completed','cli_reset')),
  ip         TEXT,
  detail     TEXT NOT NULL DEFAULT '{}',
  request_id TEXT
);
CREATE INDEX auth_events_ts ON auth_events(ts DESC);

CREATE TABLE api_tokens (                              -- P2, schema present from v1
  id           TEXT PRIMARY KEY,
  user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name         TEXT NOT NULL,
  prefix       TEXT NOT NULL,          -- first 8 chars, indexed lookup
  token_hash   TEXT NOT NULL,          -- sha256 of the full token
  scopes       TEXT NOT NULL DEFAULT '[]',
  created_at   INTEGER NOT NULL,
  last_used_at INTEGER,
  expires_at   INTEGER,
  revoked_at   INTEGER
);
CREATE UNIQUE INDEX api_tokens_prefix ON api_tokens(prefix);
