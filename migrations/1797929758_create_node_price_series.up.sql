-- Which published price series stands for each network node, per chain level.
-- Public sources report per regency or province, rarely per market: both Bandung wholesale
-- markets share Kota Bandung's PIHPS figures, Kramat Jati uses the DKI Jakarta average for
-- wholesale and its own SP2KP market series for retail, and producer areas use the West Java
-- farmgate average until a regency series exists. A series is (source, location_level,
-- location_ref); `location_name` is kept for readers. Commodity and variant come from the query.
CREATE TABLE IF NOT EXISTS node_price_series (
    node_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    chain_level TEXT NOT NULL CHECK (chain_level IN ('farmgate', 'wholesale', 'retail')),
    source TEXT NOT NULL,
    location_level TEXT NOT NULL,
    location_ref TEXT NOT NULL,
    location_name TEXT NOT NULL,
    PRIMARY KEY (node_id, chain_level)
);

INSERT INTO node_price_series
    (node_id, chain_level, source, location_level, location_ref, location_name)
VALUES
    ('caringin',    'wholesale', 'pihps', 'regency',  '27',   'Kota Bandung'),
    ('caringin',    'retail',    'sp2kp', 'regency',  '3273', 'Kota Bandung'),
    ('gedebage',    'wholesale', 'pihps', 'regency',  '27',   'Kota Bandung'),
    ('gedebage',    'retail',    'sp2kp', 'regency',  '3273', 'Kota Bandung'),
    ('kramat_jati', 'wholesale', 'pihps', 'province', '13',   'DKI Jakarta'),
    ('kramat_jati', 'retail',    'sp2kp', 'market',   '27',   'Pasar Kramat Jati'),
    ('garut',       'farmgate',  'pihps', 'province', '12',   'Jawa Barat'),
    ('cianjur',     'farmgate',  'pihps', 'province', '12',   'Jawa Barat')
ON CONFLICT (node_id, chain_level) DO NOTHING;
