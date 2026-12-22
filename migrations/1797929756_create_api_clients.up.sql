-- Clients of the data API. Only a SHA-256 digest of each key is stored; the plaintext key is
-- shown once, when it is issued. `key_prefix` is the public part of the key, used to look the
-- client up and to identify a key in logs without revealing it.
CREATE TABLE IF NOT EXISTS api_clients (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    plan TEXT NOT NULL,
    key_prefix TEXT NOT NULL UNIQUE,
    key_sha256 TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ
);
