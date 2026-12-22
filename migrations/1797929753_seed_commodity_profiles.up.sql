-- Default (tenant '') Q10 spoilage profiles. These are literature-style starting points, not
-- calibrated values; tenant-specific calibrated profiles are stored under their own tenant_id.
INSERT INTO commodity_profiles
    (commodity, tenant_id, display_name, t_ref_c, q10, r_base_pct_per_h, critical_shelf_life_h, notes)
VALUES
    ('red_chili', '', 'Red chili', 20.0, 2.5, 0.18, 48.0,
     'Highly sensitive to accumulated heat (anthracnose and fast wilting in daytime congestion).'),
    ('birds_eye_chili', '', 'Bird''s eye chili', 20.0, 2.5, 0.18, 48.0,
     'Highly sensitive to accumulated heat (anthracnose and fast wilting in daytime congestion).'),
    ('shallot', '', 'Shallot', 25.0, 1.8, 0.06, 336.0,
     'Tolerates long hauls; main risk is high humidity or rain exposure.'),
    ('leafy_greens', '', 'Leafy greens', 15.0, 3.0, 0.45, 18.0,
     'Requires a night run or a refrigerated truck.')
ON CONFLICT (commodity, tenant_id) DO NOTHING;
