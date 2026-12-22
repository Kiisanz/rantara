# Rantara Roadmap

Agreed order of work (2026-12-22). Work on one step at a time and finish it (tests, docs,
checked in the web app) before the next. Anything not listed here is out of scope until it is
added to this list on purpose.

## Now

Steps 1 and 2 were deployed on 2026-12-22, steps 3 to 5 on 2026-12-23 (migrations
`1797929763`, `1797929764`).

1. **Adjustable load.** Quantity in kg or tonnes in the web app; the API already takes
   `qty_kg`. Per-truck figures follow it.
2. **Departure time slider and best departure window.** Simulate every departure hour over the
   forecast, show net value per kg by hour, and highlight the best window. Replaces the fixed
   05:00/13:00 toggle.

## Next

3. **Market and auction window penalty.** Built. Waiting for unloading is already priced; add a price
   penalty for arriving after the busiest trading hours. Estimated until field data exists, and
   labelled as such. Built: trading hours per market and a tiered discount; corrections will
   come from the crowdsourcing feature (agreed 2026-12-22).
4. **Java-wide network and route matrix.** Built: 29 producing areas, 23 markets, 555
   corridors (`tools/route_matrix/build.py`), plus the price check. About 30 wholesale markets and 60 producing areas
   across Java with price mappings (PIHPS/SP2KP), coordinates and unloading hours. Routes from
   every producing area to every market are computed once with a temporary local OSRM (never
   the public demo server for bulk) and stored with geometry, toll, ascent and weather sample
   points. No routing server in production.
5. **Supply mode ("Pasok") first, then sell mode ("Jual").** Built: a tap on the map off the
   ranked routes opens "Titik dipilih" with both modes (`/simulations/sourcing`,
   `/simulations/selling`). A user picks a point (factory,
   warehouse); the panel ranks producing areas by landed cost per usable kg (farmgate price,
   freight, spoilage, rejects), with freshness limits as filters (hours on the road, spoilage).
   The point snaps to the nearest network location; first-mile distance is estimated. Sell mode
   reuses the engine in the other direction (from a farm to markets).

## Later (each depends on the steps above)

6. **Shipment records and post-mortem.** Client accounts save a plan, then enter actual arrival,
   QC weight and reject rate. Foundation for 8 to 10.
7. **Cold storage and transit hub directory, hold and release.** A hold leg at a cold store
   (temperature, rent per kg) when it saves more than it costs. Data is curated by hand.
8. **Per-corridor calibration.** Tune spoilage (Q10) and delay factors from actuals (step 6);
   needs enough shipments per corridor first.
9. **Truck wave coordination (slot de-confliction).** Needs many planned shipments from several
   clients on the same corridors.
10. **Corridor risk index** for insurance and supply chain financing. Can start as a derived
    index (price volatility, weather variance, climb, waiting); sellable only with months of
    actuals (step 6).
11. **More agricultural commodities.** Stays within crops; livestock is out of scope. The
    engine is already commodity-agnostic (Q10 profile, shelf life, grade model per commodity).
    Shallot and bird's eye chili are already ingested; next are garlic and rice from PIHPS and
    vegetables from SP2KP if it publishes them. Each needs a postharvest profile from the
    literature, marked as an estimate, a price mapping, and its market hours where they differ.
12. **Crowdsourced corrections.** Traders and drivers correct market unloading and trading
    hours, tolls and other estimates; reviewed before they replace the seeded values. Comes
    last; until then every estimate stays labelled as one.

## Deployment

Deployed 2026-12-22: migrations up to `1797929762`, the API with the departure sweep, the
weather timer, and the web app at https://rantara.rmaul.xyz (static files in
`/var/www/rantara-web`, nginx `sites-available/rantara-web`, shared web key in
`/etc/nginx/rantara-web-key.conf`). Steps 3 to 5 followed on 2026-12-23 (production at
migration `1797929764`). Next step is 6.
