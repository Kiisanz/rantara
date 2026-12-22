-- Route factors beyond price.
--
-- 1. Per segment: toll for a class I vehicle (pickup or light truck, what carries a ~1 t lot)
--    and total ascent. Tolls are ESTIMATES pending a check against the published BPJT tariff
--    tables; non-toll segments pay none. Ascent is the sum of climbs along the OSRM road line,
--    sampled every 300 m on the Copernicus 90 m DEM (Open-Meteo elevation API, 2026-12-22),
--    counting a rise only past 10 m to filter DEM noise.
-- 2. market_hours: when a wholesale market accepts unloading (WIB). A lot arriving outside the
--    window waits in the truck until it opens. ESTIMATES, to verify with each market's operator.
-- 3. segment_weather: hourly air temperature forecast at each segment's midpoint, written by
--    `ingestor weather` (Open-Meteo). The simulation falls back to the day/night settings when
--    no forecast covers a leg.

ALTER TABLE segments
    ADD COLUMN IF NOT EXISTS toll_cost DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (toll_cost >= 0),
    ADD COLUMN IF NOT EXISTS ascent_m DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (ascent_m >= 0);

UPDATE segments SET toll_cost = 0, ascent_m = 36 WHERE from_node = 'nagreg' AND to_node = 'cileunyi';
UPDATE segments SET toll_cost = 0, ascent_m = 1286 WHERE from_node = 'cianjur' AND to_node = 'ciawi';
UPDATE segments SET toll_cost = 0, ascent_m = 94 WHERE from_node = 'padalarang' AND to_node = 'caringin';
UPDATE segments SET toll_cost = 27000, ascent_m = 78 WHERE from_node = 'cikampek' AND to_node = 'kramat_jati';  -- Jakarta-Cikampek to Cawang
UPDATE segments SET toll_cost = 0, ascent_m = 534 WHERE from_node = 'cianjur' AND to_node = 'padalarang';
UPDATE segments SET toll_cost = 70000, ascent_m = 619 WHERE from_node = 'cileunyi' AND to_node = 'cikampek';  -- Padaleunyi, Purbaleunyi and Cipularang to Cikampek
UPDATE segments SET toll_cost = 0, ascent_m = 539 WHERE from_node = 'garut' AND to_node = 'nagreg';
UPDATE segments SET toll_cost = 9000, ascent_m = 10 WHERE from_node = 'ciawi' AND to_node = 'kramat_jati';  -- Jagorawi, Ciawi to Pasar Rebo
UPDATE segments SET toll_cost = 0, ascent_m = 26 WHERE from_node = 'cileunyi' AND to_node = 'gedebage';
UPDATE segments SET toll_cost = 9000, ascent_m = 94 WHERE from_node = 'padalarang' AND to_node = 'gedebage';  -- Padaleunyi, Padalarang to Buah Batu
UPDATE segments SET toll_cost = 9500, ascent_m = 49 WHERE from_node = 'cileunyi' AND to_node = 'caringin';  -- Padaleunyi, Cileunyi to Pasir Koja

CREATE TABLE IF NOT EXISTS market_hours (
    node_id TEXT PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
    -- Window may wrap midnight (opens 18:00, closes 08:00).
    unloading_opens TIME NOT NULL,
    unloading_closes TIME NOT NULL,
    note TEXT NOT NULL
);

INSERT INTO market_hours (node_id, unloading_opens, unloading_closes, note) VALUES
    ('caringin',    '18:00', '08:00', 'Estimate: produce trucks unload from evening; retail buyers come 01:00-06:00.'),
    ('gedebage',    '18:00', '08:00', 'Estimate: as Caringin.'),
    ('kramat_jati', '17:00', '07:00', 'Estimate: produce trucks arrive from late afternoon for the night trade.')
ON CONFLICT (node_id) DO NOTHING;

CREATE TABLE IF NOT EXISTS segment_weather (
    from_node TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    to_node TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    valid_at TIMESTAMPTZ NOT NULL,
    temp_c DOUBLE PRECISION NOT NULL,
    source TEXT NOT NULL,
    fetched_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (from_node, to_node, valid_at)
);
