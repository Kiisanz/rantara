"""Precompute the Java route matrix into a SQL migration.

Every producing area x wholesale market pair within --max-hours of driving becomes a corridor.
Routes come from a temporary OSRM server (never the public demo server), are split into legs at
0.25-degree grid crossings so corridors share legs where they share roads (one weather sample per
leg), and get toll cost (toll-road km x an estimated tariff) and climb (Copernicus DEM through the
tiles of the Copernicus GLO-90 DEM from AWS Open Data, one sample every 500 m). Responses are
cached in --cache, so a rerun only rebuilds the SQL.

    python3 tools/route_matrix/build.py --osrm http://127.0.0.1:5005 --cache /tmp/route-cache \
        --out migrations/1797929764_java_network

Standard library, plus numpy and tifffile (with imagecodecs) to read the DEM tiles: run it with
a virtual environment that has them.
"""

import argparse
import json
import math
import os
import time
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
USER_AGENT = "rantara-data-client/0.1"
GRID_DEG = 0.25
MIN_LEG_KM = 8.0
SAMPLE_M = 500.0
ASCENT_THRESHOLD_M = 10.0
SIMPLIFY_DEG = 0.0002

EXISTING_NAMES = {
    "garut": "Garut",
    "cianjur": "Cianjur",
    "caringin": "Caringin (Bandung)",
    "gedebage": "Gedebage (Bandung)",
    "kramat_jati": "Kramat Jati (Jakarta)",
}


def get_json(url, cache_path=None, delay=0.0):
    if cache_path and os.path.exists(cache_path):
        with open(cache_path) as handle:
            return json.load(handle)
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    for attempt in range(4):
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                data = json.load(response)
            break
        except Exception:  # noqa: BLE001 - transient network errors are retried
            if attempt == 3:
                raise
            time.sleep(5 * (attempt + 1))
    if cache_path:
        with open(cache_path, "w") as handle:
            json.dump(data, handle)
    time.sleep(delay)
    return data


def haversine_km(a, b):
    lon1, lat1, lon2, lat2 = map(math.radians, (a[0], a[1], b[0], b[1]))
    h = math.sin((lat2 - lat1) / 2) ** 2 + math.cos(lat1) * math.cos(lat2) * math.sin((lon2 - lon1) / 2) ** 2
    return 6371.0 * 2 * math.asin(math.sqrt(h))


def cell_of(point):
    return (math.floor((point[1] + 90) / GRID_DEG), math.floor((point[0] + 180) / GRID_DEG))


BUCKET_DEG = 0.02


def crossing(start, end):
    """Where an edge crosses a grid line, as (waypoint id, point on the road), or None.

    A waypoint is the place a road crosses a grid line, not a grid cell: routes driving the
    same road in either direction meet at the same point, so their geometries join there.
    Crossings within BUCKET_DEG (about 2 km) along the same line share one waypoint.
    """
    a, b = cell_of(start), cell_of(end)
    if a == b:
        return None
    if a[1] != b[1]:
        line = max(a[1], b[1])
        lon = line * GRID_DEG - 180
        t = (lon - start[0]) / (end[0] - start[0])
        lat = start[1] + (end[1] - start[1]) * t
        return f"wp_e{line}_{round((lat + 90) / BUCKET_DEG)}", (round(lon, 5), round(lat, 5))
    line = max(a[0], b[0])
    lat = line * GRID_DEG - 90
    t = (lat - start[1]) / (end[1] - start[1])
    lon = start[0] + (end[0] - start[0]) * t
    return f"wp_n{line}_{round((lon + 180) / BUCKET_DEG)}", (round(lon, 5), round(lat, 5))


def route_edges(route):
    """(from, to, km, seconds, toll) for every consecutive coordinate pair of the route."""
    edges = []
    for leg in route["legs"]:
        for step in leg["steps"]:
            coords = step["geometry"]["coordinates"]
            classes = set()
            for intersection in step.get("intersections", []):
                classes.update(intersection.get("classes", []))
            toll = "toll" in classes
            pieces = [(coords[i], coords[i + 1], haversine_km(coords[i], coords[i + 1])) for i in range(len(coords) - 1)]
            total = sum(km for _, _, km in pieces) or 1.0
            for start, end, km in pieces:
                if km > 0:
                    edges.append((start, end, km, step["duration"] * km / total, toll))
    return edges


def split_legs(edges, origin_id, destination_id, waypoints):
    """Legs between waypoints: cut where the route crosses a grid line, once a leg is long enough.

    `waypoints` maps id to position; the first route at a crossing sets it and later routes
    cut their legs at that same position, so every leg ends exactly on its waypoint.
    """
    legs = []
    current = {"from": origin_id, "coords": [edges[0][0]], "km": 0.0, "s": 0.0, "toll_km": 0.0}
    for start, end, km, seconds, toll in edges:
        cross = crossing(start, end) if current["km"] + km >= MIN_LEG_KM else None
        if cross and cross[0] != current["from"]:
            wid, point = cross
            point = waypoints.setdefault(wid, point)
            # Split the edge at the crossing: distance and time in proportion.
            share = haversine_km(start, point) / km if km else 0.0
            share = min(max(share, 0.0), 1.0)
            current["coords"].append(list(point))
            current["km"] += km * share
            current["s"] += seconds * share
            current["toll_km"] += km * share if toll else 0.0
            current["to"] = wid
            legs.append(current)
            rest = 1.0 - share
            current = {
                "from": wid,
                "coords": [list(point), end],
                "km": km * rest,
                "s": seconds * rest,
                "toll_km": km * rest if toll else 0.0,
            }
            continue
        current["coords"].append(end)
        current["km"] += km
        current["s"] += seconds
        current["toll_km"] += km if toll else 0.0
    if legs and current["km"] < MIN_LEG_KM:
        # Fold a short tail into the previous leg.
        last = legs[-1]
        last["coords"].extend(current["coords"][1:])
        for key in ("km", "s", "toll_km"):
            last[key] += current[key]
        last["to"] = destination_id
    else:
        current["to"] = destination_id
        legs.append(current)
    return legs


def samples(coords, spacing_m):
    """Points every `spacing_m` along a line, ends included."""
    points = [coords[0]]
    carried = 0.0
    for a, b in zip(coords, coords[1:]):
        km = haversine_km(a, b)
        if km == 0:
            continue
        position = spacing_m / 1000.0 - carried
        while position <= km:
            t = position / km
            points.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
            position += spacing_m / 1000.0
        carried = (carried + km) % (spacing_m / 1000.0)
    points.append(coords[-1])
    return points


def key_of(point):
    return f"{point[1]:.3f},{point[0]:.3f}"


DEM_URL = "https://copernicus-dem-90m.s3.amazonaws.com/{name}/{name}.tif"


def dem_tile_name(lat_floor, lon_floor):
    ns = "N" if lat_floor >= 0 else "S"
    ew = "E" if lon_floor >= 0 else "W"
    return f"Copernicus_DSM_COG_30_{ns}{abs(lat_floor):02d}_00_{ew}{abs(lon_floor):03d}_00_DEM"


def load_dem_tile(lat_floor, lon_floor, tile_dir):
    """(array, west, north, dx, dy) for a 1-degree tile, or None over open sea (no tile)."""
    import tifffile  # noqa: PLC0415 - only the DEM step needs it

    name = dem_tile_name(lat_floor, lon_floor)
    path = os.path.join(tile_dir, name + ".tif")
    if not os.path.exists(path):
        request = urllib.request.Request(DEM_URL.format(name=name), headers={"User-Agent": USER_AGENT})
        try:
            with urllib.request.urlopen(request, timeout=120) as response, open(path + ".part", "wb") as out:
                out.write(response.read())
        except urllib.error.HTTPError as error:
            if error.code in (403, 404):
                return None
            raise
        os.replace(path + ".part", path)
        print(f"dem: {name}", flush=True)
    with tifffile.TiffFile(path) as tif:
        page = tif.pages[0]
        scale = page.tags["ModelPixelScaleTag"].value
        tie = page.tags["ModelTiepointTag"].value
        return page.asarray(), tie[3], tie[4], scale[0], scale[1]


def fetch_elevations(keys, tile_dir):
    os.makedirs(tile_dir, exist_ok=True)
    tiles, out = {}, {}
    for key in set(keys):
        lat, lon = map(float, key.split(","))
        cell = (math.floor(lat), math.floor(lon))
        if cell not in tiles:
            tiles[cell] = load_dem_tile(*cell, tile_dir)
        tile = tiles[cell]
        if tile is None:
            out[key] = 0.0
            continue
        data, west, north, dx, dy = tile
        row = min(max(int((north - lat) / dy), 0), data.shape[0] - 1)
        col = min(max(int((lon - west) / dx), 0), data.shape[1] - 1)
        out[key] = float(data[row, col])
    return out


def ascent(elevations):
    total, reference = 0.0, elevations[0]
    for value in elevations[1:]:
        if value - reference >= ASCENT_THRESHOLD_M:
            total += value - reference
            reference = value
        elif value < reference:
            reference = value
    return total


def simplify(coords, tolerance):
    """Douglas-Peucker on lon/lat degrees."""
    if len(coords) < 3:
        return coords
    keep = [False] * len(coords)
    keep[0] = keep[-1] = True
    stack = [(0, len(coords) - 1)]
    while stack:
        first, last = stack.pop()
        ax, ay = coords[first]
        bx, by = coords[last]
        dx, dy = bx - ax, by - ay
        norm = math.hypot(dx, dy) or 1e-12
        best, index = 0.0, None
        for i in range(first + 1, last):
            px, py = coords[i]
            distance = abs(dy * px - dx * py + bx * ay - by * ax) / norm
            if distance > best:
                best, index = distance, i
        if index is not None and best > tolerance:
            keep[index] = True
            stack.extend([(first, index), (index, last)])
    return [c for c, k in zip(coords, keep) if k]


def encode_polyline(coords, precision=5):
    factor = 10**precision
    out, prev_lat, prev_lon = [], 0, 0
    for lon, lat in coords:
        lat_i, lon_i = round(lat * factor), round(lon * factor)
        for value in (lat_i - prev_lat, lon_i - prev_lon):
            value = ~(value << 1) if value < 0 else value << 1
            while value >= 0x20:
                out.append(chr((0x20 | (value & 0x1F)) + 63))
                value >>= 5
            out.append(chr(value + 63))
        prev_lat, prev_lon = lat_i, lon_i
    return "".join(out)


def sql_text(value):
    return "NULL" if value is None else "'" + str(value).replace("'", "''") + "'"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--osrm", required=True)
    parser.add_argument("--cache", required=True)
    parser.add_argument("--out", required=True, help="migration path without .up.sql/.down.sql")
    parser.add_argument("--max-hours", type=float, default=12.0)
    parser.add_argument("--truck-factor", type=float, default=1.4, help="truck time over OSRM car time")
    parser.add_argument("--toll-per-km", type=float, default=1100.0, help="class I tariff, rupiah per km")
    args = parser.parse_args()
    os.makedirs(os.path.join(args.cache, "routes"), exist_ok=True)

    with open(os.path.join(HERE, "nodes.json")) as handle:
        nodes = json.load(handle)
    markets = [(m["id"], (m["lon"], m["lat"])) for m in nodes["markets"] + nodes["existing_markets"]]
    producers = [(p["id"], (p["lon"], p["lat"])) for p in nodes["producers"] + nodes["existing_producers"]]
    names = dict(EXISTING_NAMES)
    names.update({m["id"]: m["name"].split(" (")[-1].rstrip(")") if "(" in m["name"] else m["name"] for m in nodes["markets"]})
    names.update({p["id"]: p["name"].replace(" Production Area", "") for p in nodes["producers"]})

    # 1. Which pairs are within reach: one OSRM table request.
    points = producers + markets
    coords = ";".join(f"{lon:.5f},{lat:.5f}" for _, (lon, lat) in points)
    sources = ";".join(str(i) for i in range(len(producers)))
    destinations = ";".join(str(len(producers) + i) for i in range(len(markets)))
    table = get_json(
        f"{args.osrm}/table/v1/driving/{coords}?sources={sources}&destinations={destinations}&annotations=duration,distance",
        os.path.join(args.cache, "table.json"),
    )
    pairs = []
    for i, (origin, _) in enumerate(producers):
        for j, (destination, _) in enumerate(markets):
            seconds = table["durations"][i][j]
            if seconds is not None and seconds * args.truck_factor <= args.max_hours * 3600:
                pairs.append((i, j))
    print(f"pairs within {args.max_hours} h: {len(pairs)} of {len(producers) * len(markets)}", flush=True)

    # 2. Routes with steps (for toll roads), split into legs.
    corridors, waypoints = [], {}
    for n, (i, j) in enumerate(pairs):
        origin, a = producers[i]
        destination, b = markets[j]
        url = f"{args.osrm}/route/v1/driving/{a[0]:.5f},{a[1]:.5f};{b[0]:.5f},{b[1]:.5f}?overview=false&steps=true&geometries=geojson"
        route = get_json(url, os.path.join(args.cache, "routes", f"{origin}__{destination}.json"))["routes"][0]
        edges = route_edges(route)
        legs = split_legs(edges, origin, destination, waypoints)
        corridors.append({"origin": origin, "destination": destination, "legs": legs, "km": sum(l["km"] for l in legs)})
        if n % 50 == 0:
            print(f"routes: {n + 1}/{len(pairs)}", flush=True)

    # 3. Elevation along every leg.
    leg_samples = []
    for corridor in corridors:
        for leg in corridor["legs"]:
            leg["samples"] = [key_of(p) for p in samples(leg["coords"], SAMPLE_M)]
            leg_samples.extend(leg["samples"])
    elevations = fetch_elevations(leg_samples, os.path.join(args.cache, "dem"))
    for corridor in corridors:
        for leg in corridor["legs"]:
            values = [elevations[k] for k in leg["samples"] if elevations.get(k) is not None]
            leg["ascent_m"] = round(ascent(values)) if values else 0
            leg["elev_m"] = round(max(values)) if values else None

    # 4. Readable waypoint names: the nearest town or district.
    # A short tail folded into the last leg can leave a crossing no leg ends at.
    used = {leg["to"] for corridor in corridors for leg in corridor["legs"]}
    waypoints = {wid: point for wid, point in waypoints.items() if wid in used}
    for corridor in corridors:
        path = [corridor["legs"][0]["from"]] + [leg["to"] for leg in corridor["legs"]]
        assert len(path) == len(set(path)), f"{corridor['origin']}->{corridor['destination']} revisits a waypoint"
    waypoint_names = name_waypoints(waypoints, os.path.join(args.cache, "places.json"))
    write_sql(args, nodes, names, corridors, waypoints, waypoint_names)


def name_waypoints(waypoints, cache_file):
    """Reverse-geocode each waypoint (Nominatim, zoom 14, 1 request per 1.1 s, cached)."""
    known = {}
    if os.path.exists(cache_file):
        with open(cache_file) as handle:
            known = json.load(handle)
    for n, (wid, (lon, lat)) in enumerate(sorted(waypoints.items())):
        if wid in known:
            continue
        data = get_json(
            f"https://nominatim.openstreetmap.org/reverse?format=jsonv2&zoom=14&lat={lat:.5f}&lon={lon:.5f}",
            delay=1.1,
        )
        address = data.get("address", {})
        place = next(
            (address[k] for k in ("village", "suburb", "town", "city_district", "municipality", "city", "county") if address.get(k)),
            None,
        )
        area = next((address[k] for k in ("city", "county", "regency") if address.get(k) and address.get(k) != place), None)
        known[wid] = f"{place}, {area}" if place and area else (place or wid)
        with open(cache_file, "w") as handle:
            json.dump(known, handle, ensure_ascii=False)
        if n % 25 == 0:
            print(f"places: {n + 1}/{len(waypoints)}", flush=True)
    return known


def write_sql(args, nodes, names, corridors, waypoints, waypoint_names):
    up = [
        "-- Java network, generated by tools/route_matrix/build.py (do not edit by hand).",
        "-- Routes: OSRM car profile on the OpenStreetMap Java extract (Geofabrik), driving time x",
        f"-- {args.truck_factor} for a loaded truck, pairs within {args.max_hours} h. Legs split where roads cross the 0.25-degree",
        "-- grid (waypoints), so corridors share legs (and weather samples) where they share roads. Toll:",
        f"-- toll-road km x Rp{args.toll_per_km:.0f} (class I, ESTIMATE). Climb: Copernicus GLO-90 DEM every",
        f"-- {SAMPLE_M:.0f} m, rises past {ASCENT_THRESHOLD_M:.0f} m. Market hours of the new markets are ESTIMATES.",
        "-- Replaces the hand-built West Java corridors and their hubs.",
        "",
        "DELETE FROM corridors;",
        "DELETE FROM segment_weather;",
        "DELETE FROM nodes WHERE node_type = 'hub';",
        "ALTER TABLE nodes DROP CONSTRAINT IF EXISTS nodes_node_type_check;",
        "ALTER TABLE nodes ADD CONSTRAINT nodes_node_type_check CHECK (node_type IN ('producer', 'market', 'hub', 'waypoint'));",
        "",
        "INSERT INTO nodes (id, name, node_type, region_code, geom) VALUES",
    ]
    rows = []
    for m in nodes["markets"]:
        rows.append(f"    ({sql_text(m['id'])}, {sql_text(m['name'])}, 'market', NULL, ST_SetSRID(ST_MakePoint({m['lon']}, {m['lat']}), 4326))")
    for p in nodes["producers"]:
        rows.append(f"    ({sql_text(p['id'])}, {sql_text(p['name'])}, 'producer', NULL, ST_SetSRID(ST_MakePoint({p['lon']}, {p['lat']}), 4326))")
    for wid, (lon, lat) in sorted(waypoints.items()):
        rows.append(f"    ({sql_text(wid)}, {sql_text(waypoint_names.get(wid, wid))}, 'waypoint', NULL, ST_SetSRID(ST_MakePoint({lon:.5f}, {lat:.5f}), 4326))")
    up.append(",\n".join(rows) + "\nON CONFLICT (id) DO NOTHING;\n")

    up.append("INSERT INTO node_price_series (node_id, chain_level, source, location_level, location_ref, location_name) VALUES")
    rows = []
    for m in nodes["markets"]:
        w = m["wholesale"]
        rows.append(f"    ({sql_text(m['id'])}, 'wholesale', {sql_text(w['source'])}, {sql_text(w['level'])}, {sql_text(w['ref'])}, {sql_text(w['name'])})")
    for p in nodes["producers"]:
        f = p["farmgate"]
        rows.append(f"    ({sql_text(p['id'])}, 'farmgate', {sql_text(f['source'])}, {sql_text(f['level'])}, {sql_text(f['ref'])}, {sql_text(f['name'])})")
    up.append(",\n".join(rows) + "\nON CONFLICT (node_id, chain_level) DO NOTHING;\n")

    up.append("INSERT INTO market_hours (node_id, unloading_opens, unloading_closes, note, peak_starts, peak_ends) VALUES")
    rows = [
        f"    ({sql_text(m['id'])}, '18:00', '08:00', 'Estimate: typical night trade of a regional wholesale market.', '02:00', '06:00')"
        for m in nodes["markets"]
    ]
    up.append(",\n".join(rows) + "\nON CONFLICT (node_id) DO NOTHING;\n")

    up.append("INSERT INTO corridors (id, name, description) VALUES")
    rows = []
    for c in corridors:
        toll_share = sum(l["toll_km"] for l in c["legs"]) / c["km"] * 100 if c["km"] else 0
        rows.append(
            f"    ({sql_text(c['origin'] + '_' + c['destination'])}, {sql_text(names[c['origin']] + ' -> ' + names[c['destination']])}, "
            f"{sql_text(f'Generated route, {c[chr(107) + chr(109)]:.0f} km, {toll_share:.0f}% on toll roads.')})"
        )
    up.append(",\n".join(rows) + ";\n")

    up.append(
        "INSERT INTO segments (corridor_id, seq, from_node, to_node, distance_km, baseline_min, road_class, road_factor, elev_m, toll_cost, ascent_m, geom)\n"
        "SELECT v.corridor_id, v.seq, v.from_node, v.to_node, v.distance_km, v.baseline_min, v.road_class, v.road_factor, v.elev_m, v.toll_cost, v.ascent_m,\n"
        "       ST_SetSRID(ST_LineFromEncodedPolyline(v.line, 5), 4326)\n"
        "FROM (VALUES"
    )
    rows = []
    for c in corridors:
        corridor_id = c["origin"] + "_" + c["destination"]
        for seq, leg in enumerate(c["legs"], start=1):
            toll = leg["toll_km"] / leg["km"] >= 0.5 if leg["km"] else False
            line = encode_polyline(simplify(leg["coords"], SIMPLIFY_DEG))
            toll_cost = round(leg["toll_km"] * args.toll_per_km / 500) * 500
            rows.append(
                f"    ({sql_text(corridor_id)}, {seq}, {sql_text(leg['from'])}, {sql_text(leg['to'])}, {leg['km']:.1f}::double precision, "
                f"{leg['s'] * args.truck_factor / 60:.1f}::double precision, {'toll' if toll else 'non_toll'!r}, {1.0 if toll else 1.3}::double precision, "
                f"{'NULL' if leg['elev_m'] is None else leg['elev_m']}::double precision, {toll_cost}::double precision, {leg['ascent_m']}::double precision, {sql_text(line)})"
            )
    up.append(",\n".join(rows))
    up.append(") AS v(corridor_id, seq, from_node, to_node, distance_km, baseline_min, road_class, road_factor, elev_m, toll_cost, ascent_m, line);\n")

    down = [
        "-- Removes the generated Java network. The hand-built West Java corridors it replaced are",
        "-- not restored: rebuild the database from the migrations before 1797929764 for those.",
        "DELETE FROM corridors;",
        "DELETE FROM segment_weather;",
        "DELETE FROM market_hours WHERE node_id IN (" + ", ".join(sql_text(m["id"]) for m in nodes["markets"]) + ");",
        "DELETE FROM node_price_series WHERE node_id IN ("
        + ", ".join(sql_text(n["id"]) for n in nodes["markets"] + nodes["producers"])
        + ");",
        "DELETE FROM nodes WHERE node_type = 'waypoint' OR id IN ("
        + ", ".join(sql_text(n["id"]) for n in nodes["markets"] + nodes["producers"])
        + ");",
        "ALTER TABLE nodes DROP CONSTRAINT IF EXISTS nodes_node_type_check;",
        "ALTER TABLE nodes ADD CONSTRAINT nodes_node_type_check CHECK (node_type IN ('producer', 'market', 'hub'));",
        "",
    ]
    with open(args.out + ".up.sql", "w") as handle:
        handle.write("\n".join(up))
    with open(args.out + ".down.sql", "w") as handle:
        handle.write("\n".join(down))
    legs = sum(len(c["legs"]) for c in corridors)
    shared = len({(l["from"], l["to"]) for c in corridors for l in c["legs"]})
    print(f"corridors {len(corridors)}, legs {legs}, distinct legs {shared}, waypoints {len(waypoints)}")


if __name__ == "__main__":
    main()
