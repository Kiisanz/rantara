-- Main trading hours per wholesale market (WIB). A lot sold after them fetches less: the
-- simulation discounts the destination price by how late it is (`Simulation:PeakPenalty`).
-- ESTIMATES from general market practice, to correct from traders' reports.
ALTER TABLE market_hours
    ADD COLUMN IF NOT EXISTS peak_starts TIME NULL,
    ADD COLUMN IF NOT EXISTS peak_ends TIME NULL;

UPDATE market_hours SET peak_starts = '02:00', peak_ends = '06:00' WHERE node_id IN ('caringin', 'gedebage');
UPDATE market_hours SET peak_starts = '00:00', peak_ends = '05:00' WHERE node_id = 'kramat_jati';
