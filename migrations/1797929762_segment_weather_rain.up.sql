-- Rain per segment and hour, from the same Open-Meteo forecast as the temperature:
-- `precip_mm` is the precipitation over the preceding hour, `precip_prob_pct` the chance of
-- any (absent for past hours). Both optional: older rows and gaps stay NULL.
ALTER TABLE segment_weather
    ADD COLUMN precip_mm DOUBLE PRECISION NULL CHECK (precip_mm >= 0),
    ADD COLUMN precip_prob_pct DOUBLE PRECISION NULL
        CHECK (precip_prob_pct BETWEEN 0 AND 100);
