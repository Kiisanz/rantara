DELETE FROM commodity_profiles
WHERE tenant_id = ''
  AND commodity IN ('red_chili', 'birds_eye_chili', 'shallot', 'leafy_greens');
