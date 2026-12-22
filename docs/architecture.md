# Rantara Architecture

Rantara is a control tower for perishable-commodity logistics across Indonesian corridors. It
answers one question for a trader holding a lot:

> Where should this lot go, by which corridor, at what time, and what is it worth **net** on arrival?

Four intelligence layers feed that answer:

1. **Corridor timetable** – baseline travel times per segment, shelf-life limits, market
   opening/unloading windows, and alternative routes.
2. **Risk radar** – weather, road and sea conditions, and hub queues, projected into a realistic
   ETA and expected spoilage / grade loss.
3. **Price intelligence** – cross-market spreads at the right chain level and grade, net of
   freight, reject risk and data lag.
4. **Field signals** – reports from drivers, collectors and cold-storage operators, weighted by
   reporter reputation and time decay.

## Workspace layout

| Path | Kind | License | Responsibility |
|---|---|---|---|
| `crates/domain` | library | Apache-2.0 | Domain types and validation. Pure data, no I/O. |
| `crates/engine` | library | Apache-2.0 | Deterministic models: Q10 spoilage, grade model, net value, ranking. Pure functions. |
| `crates/ingest` | library | Apache-2.0 | Source connectors (Bapanas, PIHPS) and label mappings (`mappings/*.json`). |
| `crates/store` | library | Apache-2.0 | PostGIS repositories, registered in the DI container via `add_store`. |
| `apps/api` | host | – | HTTP API (`/api/v1/*`), OpenAPI at `/openapi.json`, Scalar UI at `/scalar`. |
| `apps/ingestor` | host | – | `migrate` and `ingest` jobs. |
| `migrations/` | SQL | – | Schema and seed data. |

Dependency direction: `apps/* -> store, engine, ingest -> domain`. `engine` and `domain` never
depend on `store`; the mapping from stored segments to engine inputs happens in the app layer.

### Inside a host

```
main.rs        thin entry point
startup.rs     composition root: configuration sources, DI registrations, pipeline
settings.rs    typed configuration sections (Options<T>)
endpoints/     one module per resource; handlers only translate HTTP <-> services
services/      application services (scoped, resolved from DI)
dto/           request/response contracts with JSON Schema for OpenAPI
error.rs       ApiError -> HTTP problem details
```

Handlers receive dependencies with `FromServices<T>`; nothing passes a pool or `DbContext`
through function parameters. Repositories are scoped services wrapping the request's `DbContext`.

Layering rule: an endpoint resolves one service, calls one method and maps the result to HTTP.
Endpoints never resolve a repository or touch the database; services own validation, defaults
and every store call.

## Configuration

Sources, last one wins:

1. `appsettings.json` (committed, no secrets)
2. `appsettings.{RUSTNX_ENVIRONMENT}.json` (e.g. `Development`, local defaults only)
3. Environment variables, `Section__Key` (e.g. `Database__ConnectionString`); a `.env` file at
   the workspace root is loaded into the environment if present (see `.env.example`)
4. Command-line arguments, `--Section:Key=value`

The database connection string is validated at startup; an empty value stops the host with a
message naming the setting. Simulation defaults (freight rate, reject rate, queue and handling
cost, day/night temperatures, grade model) live in the `Simulation` section.

## Simulation pricing

`POST /simulations` values every corridor with published prices, not fixtures: the newest
wholesale price of the series standing for the destination and the newest farmgate price of
the origin's series (`node_price_series`, migration `1797929758`), for the requested variant
(defaulted per commodity by `Simulation:DefaultVariants`). Only prices observed within
`Simulation:MaxPriceAgeDays` before `as_of` (default today, WIB) count; corridors without one are
listed under `skipped`. Published prices are ungraded averages and are used as the grade-A
reference. Each evaluation returns the prices it used (`destination_price`,
`origin_farmgate_price`), `net_per_kg` and `uplift_pct`. `as_of` replays a past day.

## Route factors

Besides price, each corridor is valued with (migrations `1797929759`, `1797929760`,
`1797929762`):

- **Temperature per leg.** With a `depart_hour`, the simulation times every segment from the
  departure and takes the hourly air temperature forecast at the segment's midpoint for that
  hour (`segment_weather`, written by `ingestor weather` from Open-Meteo). Legs without a
  forecast within 90 minutes use `Simulation:DayTempC`/`NightTempC` by the local hour. Each leg
  reports its `temp_source`.
- **Rain per leg.** The same forecast hour gives the rain (`precip_mm`, and `precip_prob_pct`
  for future hours). Rain in BMKG's hourly bands slows the leg: light (1–5 mm/h) ×1.10,
  moderate (5–10) ×1.20, heavy (10+) ×1.35 (`Simulation:Rain`, estimates). The longer drive
  moves the arrival, so it can change the wait at the market and the spoilage. Each leg
  reports `rain`, `precip_mm` and `rain_delay_min`; the evaluation sums `rain_delay_min`. Rain
  while parked does not lengthen the wait.
- **Unloading hours.** `market_hours` holds when each market accepts unloading (WIB, may wrap
  midnight). A lot arriving outside the window waits parked until it opens; the wait is a leg
  at the destination's temperature with road factor 1, so spoilage keeps running and can cost a
  grade (`engine::UnloadingWindow`).
- **Trading hours.** `market_hours.peak_starts/peak_ends` are each market's main trading hours
  (estimates). The lot is sold when unloaded (arrival plus any wait). Ready during them, or
  nearer the next start than the last end, it is on time: waiting for the market is already
  the wait leg. Otherwise it is late by the hours since they ended, and the destination price
  drops by `Simulation:PeakPenalty` (2 % up to 2 h, 5 % up to 6 h, 8 % beyond;
  `engine::PeakWindow`). The evaluation reports `peak_window`, `hours_late`,
  `peak_discount_pct` and `peak_discount_value` (rupiah, already in `gross_value`). Holding a
  lot from unloading until the next trading hours is not costed yet.
- **Toll and climb.** `segments.toll_cost` (class I vehicle) and `segments.ascent_m` (summed
  climbs along the road, Copernicus DEM) add toll and `Simulation:AscentCostPer100mPerTon` to
  the distance freight. Road roughness stays in `road_factor` (spoilage multiplier).

Tolls and unloading hours are estimates to verify (BPJT tariffs, market operators); the
response's `assumptions` say so per corridor.

## Price check

Before ranking, each market's wholesale price is checked against the other markets' newest
prices for the same commodity and variant (`engine::price_check`, `Simulation:PriceCheck`):

- **stale**: the series has not changed for `stale_days` (10) or more days, so it is probably
  carried forward;
- **outlier**: it is more than `outlier_pct` (35 %) from the median of the markets' prices.

Corridors to such a market are left out of the ranking and listed under `skipped` with
`price_issue`; `markets` (one quote per market with its best corridor) carries the same flag
so the map can say "harga perlu diperiksa" instead of showing the price. The median is taken
over every market, whatever the request's filters.

## Ranking scope

`POST /simulations` takes `origin`, `destination` (node ids; unknown ids are a 400), `limit`
(up to 1000) and `include_details` (`false` drops legs and assumptions). `ranked_total` is the
count before the limit. The web app loads the top 25 without details, then the selected
route's details and its own geometry (`GET /corridors/{id}/segments`) apart.

## Java network

`migrations/1797929764_java_network` is generated by `tools/route_matrix/build.py` (do not edit
it by hand): 29 producing areas and 23 wholesale markets with PIHPS series, every pair within
12 hours of driving (555 corridors). Routes come from a temporary OSRM on the Java OSM extract
(car time ×1.4 for a loaded truck); there is no routing server in production. Legs are split
where a road crosses the 0.25° grid: such a crossing is a `waypoint` node, shared by every
corridor driving that road in either direction, so corridors share legs and weather samples.
Toll is toll-road km × Rp1,100 (estimate); climb is from the Copernicus GLO-90 DEM. Market
hours in the migration are estimates (18:00–08:00 unloading, 02:00–06:00 trading).

Different corridors can still drive different roads between the same two waypoints, so
`GET /segments/geometry` (one line per pair) is an overview only; a selected route is drawn
from its own `GET /corridors/{id}/segments`.

## Point trips (supply and sell)

For a point off the network (a factory, a warehouse, a farm):

- `POST /simulations/sourcing` ("Pasok") ranks producing areas by **landed cost per usable kg**
  at the point: farmgate price, freight, toll, climb, handling, spoilage and rejects
  (`engine::landed_cost`).
- `POST /simulations/selling` ("Jual") ranks markets by net value per kg for a lot leaving the
  point, valued at the nearest producing area's farmgate price.

The point joins the network at the nodes within `Simulation:PointAccess:SnapRadiusKm` (30 km;
farther is a 400), up to `MaxCandidates` (6): producing areas and waypoints for sourcing, any
node but a market for selling. The stretch between the point and that node is not routed: it
is the straight distance × `DetourFactor` (1.3) at `SpeedKmh` (35), a non-toll leg labelled as
an estimate (`access`). Each producing area (or market) keeps its quickest way. `max_hours` and
`max_spoilage_pct` filter the options; what is left out is listed under `excluded` with a
`kind` (`too_long`, `too_much_spoilage`, `no_price`, `price_check`).

## Departure sweep

`POST /api/v1/simulations/departures` values the same lot at every hourly departure (default
the next 24 hours from the next full hour, up to 48, within the 3-day forecast horizon). Prices,
market hours and forecasts are loaded once and each hour is ranked in memory
(`SimulationService::load` and `rank`, shared with `POST /simulations`). Each hour lists every
corridor's net value per kg, arrival, wait, rain delay and spoilage, best first. The best window
is the best hour widened to neighbouring hours within `Simulation:BestWindowTolerancePct`
(0.5 %) of it; on a tie the earlier departure wins. Sweeps are not stored.

`POST /simulations` takes `departs_at` (local date and time) as well as `depart_hour`, so a
departure after midnight or on another day can be simulated in full.

Freight is still linear in tonne-km and the toll is for a class I vehicle whatever the load, so
a larger load only gains from spreading the per-truck costs (queue, handling, toll). Per-truck
tariffs by vehicle class are not modelled yet.

## Anomalies

`GET /api/v1/anomalies` flags what looks wrong rather than merely large (moves are `GET /feed`),
over the last 30 days (`apps/api/src/services/anomalies.rs`):

- `price_outlier`: the newest value is far from the series' own median (robust z ≥ 3.5,
  ≥ 15 %) and moved at least 25 points unlike its peers (same commodity, variant and chain
  level), so a market-wide rally is not reported series by series;
- `stale_value`: the same value on 7+ consecutive observation days of a series that moved
  before (likely carried forward);
- `inverted_chain`: farmgate above wholesale, or wholesale above retail, at the same place and day;
- `late_source`: a source with no new day for 3+ calendar days.

Most severe first. `GET /api/v1/segments/geometry` gives each road segment once (`from|to`), which
the web app colors by the temperature at which the selected route passes it.

## Web app

`apps/web` is a client-only Vite app (not part of the Cargo workspace: `exclude` in the root
`Cargo.toml`). It reads only the public API: `GET /nodes`, `GET /corridors/geometry`,
`GET /segments/geometry`, `POST /simulations`, `GET /feed` and `GET /anomalies`; it does no
pricing of its own. Corridor geometry follows the roads (migration `1797929757`, OSRM).

The panel (a sidebar on desktop, a bottom sheet on phones) shows one thing at a time: the
overview (best route, ranking, changes), one route (key figures, the trip leg by leg, the money
per kg) or one place (unloading hours and whether open now, the price used, temperature, the
market's day as a 24-hour strip with arrivals, and its routes). Rows, lines and markers open
those views; Escape or "Semua rute" goes back.

The overview names what the ranking is for in one row ("Berangkat besok 04.00 · Pikap, 1 ton"),
which opens the trip view: the departure sweep as hourly bars with the best window and a slider,
and the truck (pikap 1 t, engkel 2,5 t, double 5 t, fuso 8 t, drawn on one scale) or any other
load up to 30 t. The ranking and map follow live; each departure and load is simulated once and
cached in the page. The default departure is the best one of the sweep. Interface text is
formal Indonesian.

On the map, the selected route is drawn segment by segment in the color of the air temperature
when it is passed (legend pill), and market markers show whether unloading is open now (WIB).
High and medium anomalies are summarized in one dismissible pill over the map (in the sheet's
summary on phones) that opens the "Perlu dicek" list in the Perubahan tab.

## API access

`apps/api/src/access/` wires rustnx built-ins: `ApiKeyHandler` (registered through
`add_scheme_factory` so its validator can use the database pool) for authentication, the default
authorization policy on protected groups, and one rustnx `TokenBucketLimiter` per plan behind a
small `RateLimiter` that routes partition keys (`<plan>|client:<id>` or `anonymous|ip:<addr>`) to
the right bucket. Endpoint modules create their groups with `endpoints::protected_group`, which
applies both. Key format and hashing live in `store::api_keys`.

## Data access

Repositories use the rustnx-data fluent API by default: entities in `crates/store/src/entities/`
(`#[derive(Entity)]`), queried through `DbContext::set::<E>()` with `filter`, `order_by`,
`group_by`/`select` and aggregates. Raw SQL (sqlx on the context's pool) is used only where the
builder cannot express the query, and each such method says why in its doc comment:

| Case | Where |
|---|---|
| PostGIS functions (`ST_AsGeoJSON`, `ST_DWithin`, `ST_Distance`) | `NetworkRepository::list_nodes`, `segments_within_km` |
| `DISTINCT ON` / correlated subqueries | `PriceRepository::latest_for_nodes`, `MarketPriceRepository::latest` |
| `ON CONFLICT` on a natural key (the built-in `upsert` conflicts on the primary key only) | `PriceRepository::insert`, `MarketPriceRepository::upsert`, `RawPayloadRepository::save` |

Entities that omit a geometry column are read models: never `add` them. Case-insensitive filters
use `Expr::cust_with_values` with `$1` placeholders (sea-query renumbers them); never format user
input into SQL.

## Data conventions

- Code, identifiers, seed data and docs are in English. Commodity codes are slugs such as
  `red_chili`, `shallot`; chain levels are `farmgate`, `wholesale`, `retail`.
- Commodities are data (`commodity_profiles`), not an enum: adding one needs a row, not a release.
- Two price tables with different jobs: `price_observations` holds prices at routing nodes and
  feeds the simulator; `market_prices` holds every published price per market, regency or
  province (the data-API record) with a canonical `variant` (`curly`, `large`, `red`, ...) and the
  source's own label. See `docs/operations.md`.
- Personal data in source payloads (for example SP2KP's reporting-officer records) is dropped by an
  allow-list in the connector before anything is hashed or stored.
- Indonesian appears only where it is source vocabulary: raw labels published by public sources,
  kept in `crates/ingest/mappings/*.json` and in fixture payloads.

## Open-core boundary

Rule of thumb: **open the math and the protocols; keep the data, the calibration and identity
closed.** The moat is verified outcome data and the models trained on it, not the formulas.

| Open (Apache-2.0) | Proprietary (`ee/`) |
|---|---|
| Domain schema, validation, generated API types | Verified history: realized prices, spoilage outcomes, queue times |
| Connectors and parsers: price sources, weather, elevation, AIS, timetable adapters | Models calibrated on that history: ETA, spoilage, queue |
| Deterministic models: net value, ETA physics, Q10 spoilage curve, with literature defaults | Tenant- and season-calibrated parameters for those models |
| **Extension traits** the closed models implement (`SpoilageModel`, `EtaModel`, `QueueModel`, `TrustScorer`) | Multi-destination arbitrage optimizer at scale (latency, coverage) |
| SDK, webhooks, simulator UI | Reporter identity, trust graph, anti-Sybil and adversarial detection |
| Trust-score rubric (fair and auditable) | Trust-score weights and ground truth |
| Single-tenant self-host | Multi-tenancy, SSO, audit and cross-season replay storage |

Enforcement:

- `ee/` crates may depend on open crates; open crates must never depend on `ee/`
  (recorded in `rustnx.toml` boundaries).
- Closed models plug in through the open traits and are registered in the DI container, so the
  open build runs end to end with the deterministic defaults.
- Anti-manipulation must not rely on secrecy alone: assume the weights leak and keep the
  detection sound anyway.
