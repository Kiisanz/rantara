-- Daily snapshots of public price sources.
--
-- raw_payloads keeps each distinct (sanitized) response so records can be re-derived when a
-- parser changes. market_prices is the wide per-market / per-area record behind the data API;
-- its locations do not have to be routing nodes.

CREATE TABLE IF NOT EXISTS raw_payloads (
    id BIGSERIAL PRIMARY KEY,
    source TEXT NOT NULL,
    request_key TEXT NOT NULL,
    content_sha256 TEXT NOT NULL,
    content JSONB NOT NULL,
    first_fetched_at TIMESTAMPTZ NOT NULL,
    last_fetched_at TIMESTAMPTZ NOT NULL,
    UNIQUE (source, request_key, content_sha256)
);

CREATE TABLE IF NOT EXISTS market_prices (
    id BIGSERIAL PRIMARY KEY,
    source TEXT NOT NULL,
    location_level TEXT NOT NULL CHECK (location_level IN ('market', 'regency', 'province')),
    location_ref TEXT NOT NULL,
    location_name TEXT NOT NULL,
    region_code TEXT,
    province TEXT,
    market_type TEXT,
    commodity TEXT NOT NULL,
    variant TEXT NOT NULL,
    source_label TEXT NOT NULL,
    chain_level TEXT NOT NULL CHECK (chain_level IN ('farmgate', 'wholesale', 'retail')),
    price DOUBLE PRECISION NOT NULL CHECK (price > 0),
    unit TEXT NOT NULL DEFAULT 'IDR/kg',
    observed_on DATE NOT NULL,
    first_seen_at TIMESTAMPTZ NOT NULL,
    last_seen_at TIMESTAMPTZ NOT NULL,
    -- Number of times the source changed the value after it was first seen.
    revisions INTEGER NOT NULL DEFAULT 0,
    raw_payload_id BIGINT REFERENCES raw_payloads(id) ON DELETE SET NULL,
    UNIQUE NULLS NOT DISTINCT
        (source, location_level, location_ref, market_type, commodity, variant, chain_level, observed_on)
);
CREATE INDEX IF NOT EXISTS idx_market_prices_series
    ON market_prices (commodity, variant, chain_level, observed_on DESC);
CREATE INDEX IF NOT EXISTS idx_market_prices_region
    ON market_prices (region_code, observed_on DESC);
