-- Seed network for the first validation corridor: West Java chili production areas
-- (Garut, Cianjur) to the wholesale markets of Bandung (Caringin, Gedebage) and Jakarta
-- (Kramat Jati).
--
-- Coordinates are approximate. distance_km and baseline_min are ESTIMATES for a loaded truck on a
-- night run under normal traffic; replace them with measured values once GPS trip data exists.
-- elev_m is the highest point along the segment.

INSERT INTO nodes (id, name, node_type, region_code, geom) VALUES
    ('garut',       'Garut Production Area',        'producer', '3205', ST_SetSRID(ST_MakePoint(107.906, -7.212), 4326)),
    ('cianjur',     'Cianjur Production Area',      'producer', '3203', ST_SetSRID(ST_MakePoint(107.139, -6.820), 4326)),
    ('nagreg',      'Nagreg Junction',              'hub',      '3204', ST_SetSRID(ST_MakePoint(107.888, -7.017), 4326)),
    ('cileunyi',    'Cileunyi Toll Gate',           'hub',      '3204', ST_SetSRID(ST_MakePoint(107.744, -6.938), 4326)),
    ('padalarang',  'Padalarang Junction',          'hub',      '3217', ST_SetSRID(ST_MakePoint(107.475, -6.843), 4326)),
    ('cikampek',    'Cikampek Interchange',         'hub',      '3215', ST_SetSRID(ST_MakePoint(107.457, -6.416), 4326)),
    ('ciawi',       'Ciawi Toll Gate',              'hub',      '3201', ST_SetSRID(ST_MakePoint(106.857, -6.660), 4326)),
    ('caringin',    'Caringin Wholesale Market',    'market',   '3273', ST_SetSRID(ST_MakePoint(107.576, -6.933), 4326)),
    ('gedebage',    'Gedebage Wholesale Market',    'market',   '3273', ST_SetSRID(ST_MakePoint(107.693, -6.944), 4326)),
    ('kramat_jati', 'Kramat Jati Wholesale Market', 'market',   '3175', ST_SetSRID(ST_MakePoint(106.866, -6.290), 4326))
ON CONFLICT (id) DO NOTHING;

INSERT INTO corridors (id, name, description) VALUES
    ('garut_caringin',             'Garut -> Caringin (Bandung)',
     'Nagreg, Cileunyi, then the Purbaleunyi toll road to west Bandung.'),
    ('garut_gedebage',             'Garut -> Gedebage (Bandung)',
     'Nagreg and Cileunyi to east Bandung; shortest run into the city.'),
    ('garut_kramat_jati',          'Garut -> Kramat Jati (Jakarta)',
     'Nagreg, Cileunyi, Purbaleunyi and Cipularang toll roads, then Jakarta-Cikampek.'),
    ('cianjur_caringin',           'Cianjur -> Caringin (Bandung)',
     'Non-toll road through Rajamandala to Padalarang, then into west Bandung.'),
    ('cianjur_gedebage',           'Cianjur -> Gedebage (Bandung)',
     'Padalarang, then the Padaleunyi toll road across Bandung.'),
    ('cianjur_kramat_jati_puncak', 'Cianjur -> Kramat Jati via Puncak (Jakarta)',
     'Mountain pass through Cipanas and Puncak to Ciawi, then the Jagorawi toll road.')
ON CONFLICT (id) DO NOTHING;

INSERT INTO segments
    (corridor_id, seq, from_node, to_node, distance_km, baseline_min, road_class, road_factor, elev_m, geom)
SELECT
    v.corridor_id,
    v.seq::integer,
    v.from_node,
    v.to_node,
    v.distance_km::double precision,
    v.baseline_min::double precision,
    v.road_class,
    v.road_factor::double precision,
    v.elev_m::double precision,
    ST_SetSRID(ST_MakeLine(f.geom, t.geom), 4326)
FROM (VALUES
    -- Garut -> Caringin
    ('garut_caringin',             1, 'garut',      'nagreg',       30.0,  50.0, 'non_toll', 1.3,  900.0),
    ('garut_caringin',             2, 'nagreg',     'cileunyi',     17.0,  35.0, 'non_toll', 1.3,  850.0),
    ('garut_caringin',             3, 'cileunyi',   'caringin',     25.0,  35.0, 'toll',     1.0,  700.0),
    -- Garut -> Gedebage
    ('garut_gedebage',             1, 'garut',      'nagreg',       30.0,  50.0, 'non_toll', 1.3,  900.0),
    ('garut_gedebage',             2, 'nagreg',     'cileunyi',     17.0,  35.0, 'non_toll', 1.3,  850.0),
    ('garut_gedebage',             3, 'cileunyi',   'gedebage',     10.0,  20.0, 'urban',    1.2,  690.0),
    -- Garut -> Kramat Jati
    ('garut_kramat_jati',          1, 'garut',      'nagreg',       30.0,  50.0, 'non_toll', 1.3,  900.0),
    ('garut_kramat_jati',          2, 'nagreg',     'cileunyi',     17.0,  35.0, 'non_toll', 1.3,  850.0),
    ('garut_kramat_jati',          3, 'cileunyi',   'cikampek',    110.0,  85.0, 'toll',     1.0,  750.0),
    ('garut_kramat_jati',          4, 'cikampek',   'kramat_jati',  70.0,  80.0, 'urban',    1.2,  100.0),
    -- Cianjur -> Caringin
    ('cianjur_caringin',           1, 'cianjur',    'padalarang',   45.0,  75.0, 'non_toll', 1.3,  700.0),
    ('cianjur_caringin',           2, 'padalarang', 'caringin',     15.0,  30.0, 'urban',    1.2,  700.0),
    -- Cianjur -> Gedebage
    ('cianjur_gedebage',           1, 'cianjur',    'padalarang',   45.0,  75.0, 'non_toll', 1.3,  700.0),
    ('cianjur_gedebage',           2, 'padalarang', 'gedebage',     30.0,  40.0, 'toll',     1.0,  700.0),
    -- Cianjur -> Kramat Jati via Puncak
    ('cianjur_kramat_jati_puncak', 1, 'cianjur',    'ciawi',        50.0, 100.0, 'non_toll', 1.3, 1500.0),
    ('cianjur_kramat_jati_puncak', 2, 'ciawi',      'kramat_jati',  45.0,  55.0, 'toll',     1.0,  500.0)
) AS v(corridor_id, seq, from_node, to_node, distance_km, baseline_min, road_class, road_factor, elev_m)
JOIN nodes f ON f.id = v.from_node
JOIN nodes t ON t.id = v.to_node
ON CONFLICT (corridor_id, seq) DO NOTHING;
