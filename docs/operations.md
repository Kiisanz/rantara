# Operations

## Daily price snapshot

`ingestor snapshot` records public prices into two tables:

| Table | Content |
|---|---|
| `raw_payloads` | Each distinct source response (sanitized), keyed by request and SHA-256, so records can be re-derived when a parser changes. A repeated identical response only updates `last_fetched_at`. |
| `market_prices` | One row per source, location, commodity, variant, chain level and day. Locations are markets, regencies or provinces as the source publishes them; they do not have to be routing nodes. When a source changes a value later, the row is updated and `revisions` is incremented. |

Sources (configured under `Snapshot` in `apps/ingestor/appsettings.json`):

- **SP2KP**: per-market retail prices plus regency and province averages, for each configured
  province and variant. Rows are reduced to an allow-list of fields **before** hashing or storage:
  the upstream rows contain the reporting officer's name, national id number, email and phone,
  which must never be stored. SP2KP does not report on weekends.
- **PIHPS**: price grids per province and regency for traditional markets (1), wholesale (3) and
  producers (4). Each run re-reads the last `LookbackDays` days because PIHPS fills in and
  corrects recent days late; wholesale values are often carried forward between weekly updates.

### Running

```bash
cargo run -p ingestor -- snapshot                        # today (WIB)
cargo run -p ingestor -- snapshot --Snapshot:Days=30     # backfill the last 30 days
cargo run -p ingestor -- snapshot --Snapshot:Date=2026-12-20 --Snapshot:Days=7
```

Transient failures (timeouts, 5xx, 429) are retried `Retries` times with exponential backoff
starting at `RetryBackoffMs`. The run stores everything that succeeds and exits non-zero if any request failed, so a scheduler
can alert on it. Re-running is safe.

Overriding one array element on the command line (`--Snapshot:Sp2kp:VariantIds:0=2`) replaces only
that element; the rest of the array from `appsettings.json` stays. To narrow a list, edit
`appsettings.{Environment}.json`.

Requests are sequential with `RequestDelayMs` (default 1 s) between them. A daily run is about
55 requests (about a minute). Keep `UserAgent` generic; do not put personal names or addresses in it.

### Scheduling with a systemd user timer

SP2KP officers enter prices during the morning; run in the afternoon and again in the evening to
pick up late entries and revisions.

`~/.config/systemd/user/rantara-snapshot.service`:

```ini
[Unit]
Description=Rantara daily price snapshot

[Service]
Type=oneshot
WorkingDirectory=/path/to/rantara/apps/ingestor
Environment=RUSTNX_ENVIRONMENT=Production
EnvironmentFile=/path/to/rantara/.env
ExecStart=/path/to/rantara/target/release/ingestor snapshot
```

`~/.config/systemd/user/rantara-snapshot.timer`:

```ini
[Unit]
Description=Run the Rantara price snapshot twice a day

[Timer]
OnCalendar=*-*-* 14:30:00 Asia/Jakarta
OnCalendar=*-*-* 20:30:00 Asia/Jakarta
Persistent=true
RandomizedDelaySec=10min

[Install]
WantedBy=timers.target
```

```bash
cargo build --release -p ingestor
systemctl --user daemon-reload
systemctl --user enable --now rantara-snapshot.timer
loginctl enable-linger "$USER"   # keep user timers running when logged out
journalctl --user -u rantara-snapshot.service
```

The database connection string comes from configuration as everywhere else
(`Database__ConnectionString` in the environment file, or `appsettings.Production.json`).
`Persistent=true` runs a missed snapshot after the machine was off; run a short backfill
(`--Snapshot:Days=7`) after longer outages.

## API access

Every `/api/v1` route requires an API key in the `X-Api-Key` header and is rate-limited per
client according to its plan. `/health`, `/metrics` and `/openapi.json` stay public.

- **Keys** look like `rnt_<prefix>_<secret>`. Only a SHA-256 digest is stored (`api_clients`);
  the plaintext is printed once when the key is issued. The 12-character prefix identifies a key
  in listings and logs.
- **Plans** are configured under `ApiAccess:Plans` in `apps/api/appsettings.json`
  (`RequestsPerMinute`, `Burst`). A client whose plan is not configured gets `DefaultPlan`.
  Requests without a valid key are limited per client IP by `ApiAccess:Anonymous`.
- Rejections: `401` without a valid key, `429` with `Retry-After` when the plan's quota is used up.
- Validated keys are cached for `ApiAccess:CacheSeconds` (default 60); a revocation takes effect
  within that time.

Managing keys (run where the ingestor can reach the database):

```bash
cargo run -p ingestor -- api-key create "Client name" [plan]   # prints the key once
cargo run -p ingestor -- api-key list
cargo run -p ingestor -- api-key revoke <prefix>
# on the server
docker compose -p rantara -f deploy/compose.yaml run --rm ingestor api-key create "Client" standard
```

Run `api-key create` yourself and hand the key to the client over a private channel; do not paste
it into tickets or chat logs.

Behind a reverse proxy, configure forwarded headers so the anonymous limit sees the real client IP
instead of the proxy's.

## Monitoring

Monitors run outside the server, so an outage of the whole machine is noticed too.

- **Job heartbeats.** `rantara-snapshot` and `rantara-backup` call `deploy/heartbeat.sh` as
  `ExecStopPost`, which pings the URL configured in `deploy/monitoring.env` (server only, chmod
  600; see `monitoring.env.example`). With Healthchecks.io it sends `/<exit status>` and the job's
  last 40 log lines, so a failed run alerts immediately and a missing run alerts once the grace
  period passes. Uptime Kuma push URLs are supported too. Suggested checks: snapshot on cron
  `30 14,20 * * *` with timezone Asia/Jakarta and a 1 h grace period; backup on `0 22 * * *` with
  the same timezone and a 1 h grace period.
- **API uptime.** An external HTTP monitor on `https://rantara-api.rmaul.xyz/health`, expecting
  200 and the keyword `Healthy` (it returns 503 when the database is unreachable).

## Web app (`apps/web`)

Three entry points: the landing page at `/` (`index.html`, static HTML and `src/landing.css`, no
JavaScript), the map at `/peta` (`peta.html`; nginx resolves it with `try_files $uri.html`, the
dev server with a small rewrite in `vite.config.ts`) and the embed at `/embed.html`. Brand assets
and rules live in `brand/` (see `brand/README.md`).

The map is Vite + React + shadcn/ui + MapLibre (OpenFreeMap dark style, no key). It ranks corridors by net
value per kg (simulation spoilage and costs, newest published wholesale price at the
destination), shows the change feed (`GET /api/v1/feed`), and has an embeddable map at
`/embed.html` (best departure of the next 24 hours) or `/embed.html?depart=<hour 0-23>` (the
next departure at that hour). The departure sweep (`POST /simulations/departures`) costs one
request per page load and each slider position one simulation, cached in the page, which the
nginx limit below allows for comfortably. A tap on the map away from the ranked routes picks a
point and costs one request per mode and filter change (supply or sell).

```bash
cd apps/web
cp .env.example .env.local      # RANTARA_API_URL and a local API key (dev proxy only)
pnpm install
pnpm dev                        # http://localhost:5173 (landing), /peta (map); /api proxied
pnpm build                      # dist/ (index.html, peta.html, embed.html, assets/)
```

The browser never holds an API key. In development the Vite proxy adds it; in production nginx
does (`deploy/nginx/rantara-web.conf`), from a root-only include holding the key of a client on
the `web` plan, and limits requests per visitor IP since all visitors share that key.

Embed:

```html
<iframe src="https://rantara.rmaul.xyz/embed.html?depart=5" width="100%" height="420"
        style="border:0;border-radius:16px" loading="lazy" title="Rute cabai Rantara"></iframe>
```

## Weather forecast (`ingestor weather`)

Fetches the hourly air temperature, precipitation and chance of precipitation at every
segment's midpoint (Open-Meteo, no key, one request per 200 midpoints) for yesterday through the next 3 days and upserts it into `segment_weather`. Schedule:
`deploy/systemd/rantara-weather.{service,timer}`, every three hours. Without it the simulation
still works, on the day/night defaults. Optional heartbeat: `RANTARA_HEARTBEAT_WEATHER`.

```bash
sudo cp deploy/systemd/rantara-weather.* /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now rantara-weather.timer
```

## Rebuilding the Java network (`tools/route_matrix/build.py`)

Only needed when the node list (`tools/route_matrix/nodes.json`) changes. It needs a local
OSRM on the Java extract for the routes not in its cache, run temporarily and never in
production (the public OSRM demo server must not be used for bulk routing):

```bash
# on the build host: Geofabrik java-latest.osm.pbf, car profile, loopback only
docker run --rm -d --name rantara-osrm --cpus 2 --memory 6g -p 127.0.0.1:5005:5000 \
  -v ~/rantara-osrm:/data osrm/osrm-backend osrm-routed --algorithm mld /data/java.osrm
python -I tools/route_matrix/build.py --osrm http://127.0.0.1:5005 --cache <cache dir> \
  --out migrations/<timestamp>_java_network
```

The cache keeps the OSRM table and routes, DEM tiles and waypoint names (Nominatim, one request
per 1.1 s with a generic user agent), so a rerun with the same nodes needs no network. After
applying the migration, run `ingestor weather` so the new segments get forecasts.
