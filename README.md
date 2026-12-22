# Rantara

Route and market arbitrage for fresh produce in Java, Indonesia: which market pays the most
for a lot after spoilage, freight, tolls, climbs and waiting time, when to leave, and where to
buy or sell from any point on the map. Prices come from published sources (PIHPS, SP2KP);
routes are precomputed from OpenStreetMap, so there is no routing server in production.

Status: v0, exploration. Not ready for production use by third parties.

## Layout

- `apps/api` - HTTP API (`/api/v1`, OpenAPI at `/scalar`).
- `apps/ingestor` - migrations, daily price snapshots, weather.
- `apps/web` - Vite + React + MapLibre web app.
- `crates/` - `domain`, `engine` (spoilage, net value, landed cost), `ingest`, `store`.
- `tools/route_matrix` - builds the Java route network migration.
- `docs/` - architecture, data sources, operations, roadmap.

## Quick start

```bash
cp .env.example .env
docker compose up -d                     # local PostGIS on 127.0.0.1:55432
cargo run -p ingestor -- migrate
cargo run -p ingestor -- snapshot
cargo run -p api
cd apps/web && pnpm install && pnpm dev
```

See `docs/operations.md` for API keys, the web proxy and scheduling.

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd apps/web && pnpm lint && pnpm build
```

## License

Code: Apache License 2.0 (`LICENSE`). Data keeps its own terms, including ODbL for the road
network derived from OpenStreetMap: see `NOTICE`. The open-core boundary is described in
`docs/architecture.md`.
