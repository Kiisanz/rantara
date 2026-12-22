CREATE TABLE IF NOT EXISTS commodity_profiles (
    commodity TEXT NOT NULL,
    tenant_id TEXT NOT NULL DEFAULT '',
    display_name TEXT NOT NULL,
    t_ref_c DOUBLE PRECISION NOT NULL,
    q10 DOUBLE PRECISION NOT NULL,
    r_base_pct_per_h DOUBLE PRECISION NOT NULL,
    critical_shelf_life_h DOUBLE PRECISION NOT NULL,
    notes TEXT,
    PRIMARY KEY (commodity, tenant_id)
);

CREATE TABLE IF NOT EXISTS nodes (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    node_type TEXT NOT NULL CHECK (node_type IN ('producer', 'market', 'hub')),
    region_code TEXT,
    geom geometry(Point, 4326) NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_nodes_geom ON nodes USING GIST (geom);

CREATE TABLE IF NOT EXISTS corridors (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT
);

CREATE TABLE IF NOT EXISTS segments (
    corridor_id TEXT NOT NULL REFERENCES corridors(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    from_node TEXT NOT NULL REFERENCES nodes(id),
    to_node TEXT NOT NULL REFERENCES nodes(id),
    distance_km DOUBLE PRECISION NOT NULL,
    baseline_min DOUBLE PRECISION NOT NULL,
    road_class TEXT NOT NULL CHECK (road_class IN ('toll', 'non_toll', 'urban')),
    road_factor DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    elev_m DOUBLE PRECISION,
    geom geometry(LineString, 4326) NOT NULL,
    PRIMARY KEY (corridor_id, seq)
);
CREATE INDEX IF NOT EXISTS idx_segments_geom ON segments USING GIST (geom);

CREATE TABLE IF NOT EXISTS risk_zones (
    id BIGSERIAL PRIMARY KEY,
    kind TEXT NOT NULL,
    severity DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    geom geometry(MultiPolygon, 4326) NOT NULL,
    valid_from TIMESTAMPTZ NOT NULL,
    valid_to TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_risk_zones_geom ON risk_zones USING GIST (geom);

CREATE TABLE IF NOT EXISTS price_observations (
    id BIGSERIAL PRIMARY KEY,
    source TEXT NOT NULL,
    node_id TEXT NOT NULL REFERENCES nodes(id),
    commodity TEXT NOT NULL,
    grade TEXT NOT NULL DEFAULT 'A' CHECK (grade IN ('A', 'B', 'C')),
    chain_level TEXT NOT NULL CHECK (chain_level IN ('farmgate', 'wholesale', 'retail')),
    price DOUBLE PRECISION NOT NULL,
    unit TEXT NOT NULL DEFAULT 'IDR/kg',
    ts TIMESTAMPTZ NOT NULL,
    provenance JSONB NOT NULL,
    confidence DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    UNIQUE (source, node_id, commodity, grade, chain_level, ts)
);
CREATE INDEX IF NOT EXISTS idx_price_obs_lookup
    ON price_observations (commodity, node_id, chain_level, ts DESC);

CREATE TABLE IF NOT EXISTS lots (
    id UUID PRIMARY KEY,
    commodity TEXT NOT NULL,
    grade TEXT NOT NULL,
    origin_node TEXT NOT NULL REFERENCES nodes(id),
    harvest_ts TIMESTAMPTZ NOT NULL,
    qty_kg DOUBLE PRECISION NOT NULL,
    storage TEXT NOT NULL DEFAULT 'ambient',
    quality0 DOUBLE PRECISION NOT NULL DEFAULT 1.0
);

CREATE TABLE IF NOT EXISTS trips (
    id UUID PRIMARY KEY,
    lot_id UUID NOT NULL REFERENCES lots(id),
    corridor_id TEXT NOT NULL REFERENCES corridors(id),
    dest_node TEXT NOT NULL REFERENCES nodes(id),
    depart_ts TIMESTAMPTZ NOT NULL,
    status TEXT NOT NULL DEFAULT 'planned'
);

CREATE TABLE IF NOT EXISTS trip_events (
    id BIGSERIAL PRIMARY KEY,
    trip_id UUID NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    ts TIMESTAMPTZ NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb
);
CREATE INDEX IF NOT EXISTS idx_trip_events_trip ON trip_events (trip_id, ts);

CREATE TABLE IF NOT EXISTS simulations (
    id UUID PRIMARY KEY,
    lot_id UUID,
    request JSONB NOT NULL,
    response JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
