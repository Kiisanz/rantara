// Typed access to the Rantara API (`/api/v1`). Requests go to the same origin; the dev server
// or nginx adds the API key.

export type NodeType = "producer" | "market" | "hub" | "waypoint"

export interface NetworkNode {
  id: string
  name: string
  node_type: NodeType
  region_code: string | null
  geometry: { type: "Point"; coordinates: [number, number] }
}

export interface CorridorFeature {
  type: "Feature"
  id: string
  properties: {
    id: string
    name: string
    distance_km: number
    baseline_min: number
  }
  geometry:
    | { type: "LineString"; coordinates: [number, number][] }
    | { type: "MultiLineString"; coordinates: [number, number][][] }
}

/** A published price the simulation used, and where it comes from. */
export interface PriceBasis {
  price: number
  observed_on: string
  age_days: number
  source: string
  chain_level: "farmgate" | "wholesale" | "retail"
  location_level: "market" | "regency" | "province"
  location_name: string
}

/** A road segment shared by corridors; `id` is `<from>|<to>`. */
export interface SegmentFeature {
  type: "Feature"
  id: string
  properties: {
    from_node: string
    to_node: string
    road_class: string
    toll_cost: number
    ascent_m: number
  }
  geometry: { type: "LineString"; coordinates: [number, number][] }
}

export interface Anomaly {
  kind: "price_outlier" | "stale_value" | "inverted_chain" | "late_source"
  severity: "high" | "medium" | "low"
  price?: MarketPrice
  baseline_median?: number
  change_pct?: number
  peer_change_pct?: number
  unchanged_days?: number
  higher_price?: MarketPrice
  source?: string
  latest_observed_on?: string
  age_days?: number
}

export interface Anomalies {
  as_of: string
  baseline_days: number
  anomalies: Anomaly[]
}

export interface Leg {
  kind: "drive" | "wait"
  from_node: string
  to_node: string
  starts_at: string | null
  duration_h: number
  temp_c: number
  temp_source: "explicit" | "forecast" | "day_night_default"
  road_factor: number
  toll_cost: number
  ascent_m: number
  /** Forecast rain over the leg's middle hour, mm; absent without a forecast. */
  precip_mm?: number | null
  precip_prob_pct?: number | null
  rain: RainBand
  /** Driving time added by rain, already in `duration_h`. */
  rain_delay_min: number
}

/** BMKG hourly bands: light 1–5, moderate 5–10, heavy 10+ mm/hour. */
export type RainBand = "none" | "light" | "moderate" | "heavy"

export interface Evaluation {
  corridor_id: string
  /** Driving hours, without any wait at the market. */
  drive_h: number
  temp_min_c: number
  temp_max_c: number
  temp_forecast: boolean
  /** Heaviest rain band on the way. */
  rain: RainBand
  /** Node ids along the route, origin first; segment ids are `from|to`. */
  path: string[]
  departs_at: string | null
  arrives_at: string | null
  unloading_window: string | null
  wait_h: number
  /** Main trading hours (WIB), `02:00-06:00`, when known; an estimate. */
  peak_window: string | null
  /** Hours after them the lot is ready to sell; 0 when on time. */
  hours_late: number
  peak_discount_pct: number
  /** Rupiah the late sale costs the whole lot (already in the net value). */
  peak_discount_value: number
  distance_cost: number
  toll_cost: number
  climb_cost: number
  ascent_m: number
  rain_delay_min: number
  effective_grade: string
  legs: Leg[]
  corridor_name: string
  origin_id: string
  origin_name: string
  destination_price: PriceBasis
  origin_farmgate_price: PriceBasis | null
  net_per_kg: number
  uplift_pct: number | null
  destination_id: string
  destination_name: string
  distance_km: number
  spoilage_pct: number
  elapsed_h: number
  freight_cost: number
  queue_cost: number
  handling_cost: number
  within_shelf_life: boolean
}

export interface Simulation {
  variant: string
  as_of: string
  qty_kg: number
  temp_c: number | null
  reject_rate: number
  ranked: Evaluation[]
  /** Corridors ranked before `limit` applied. */
  ranked_total: number
  /** Every destination market reached, whatever the limit. */
  markets: MarketQuote[]
  skipped: SkippedCorridor[]
}

/** A destination market in a simulation: price, hours and its best corridor. */
export interface MarketQuote {
  node_id: string
  name: string
  price: number | null
  unloading_window: string | null
  peak_window: string | null
  best_corridor_id: string | null
  best_net_per_kg: number | null
  price_issue?: PriceIssue
}

/** Supply ("Pasok") or sell ("Jual") for a point off the network. */
export type PointMode = "supply" | "sell"

/** Freshness limits; absent means no limit. */
export interface TripLimits {
  maxHours?: number
  maxSpoilagePct?: number
}

/** The unrouted stretch between the point and the network (an estimate). */
export interface Access {
  node_id: string
  node_name: string
  node_type: NodeType
  straight_km: number
  road_km: number
  drive_h: number
}

export interface Source {
  origin_id: string
  origin_name: string
  corridor_id: string | null
  access: Access
  path: string[]
  farmgate_price: PriceBasis
  distance_km: number
  drive_h: number
  departs_at: string | null
  arrives_at: string | null
  temp_min_c: number
  temp_max_c: number
  rain: RainBand
  spoilage_pct: number
  effective_grade: string
  within_shelf_life: boolean
  purchase_cost: number
  freight_cost: number
  toll_cost: number
  climb_cost: number
  handling_cost: number
  total_cost: number
  usable_qty_kg: number
  landed_cost_per_kg: number
}

export interface ExcludedOption {
  id: string
  name: string
  kind: "too_long" | "too_much_spoilage" | "no_price" | "price_check"
  reason: string
}

export interface Sourcing {
  qty_kg: number
  nearest: Access
  sources: Source[]
  sources_total: number
  excluded: ExcludedOption[]
}

export type Outlet = Evaluation & { access: Access }

export interface Selling {
  qty_kg: number
  nearest: Access
  farmgate_price: PriceBasis | null
  outlets: Outlet[]
  outlets_total: number
  excluded: ExcludedOption[]
}

/** Which corridors a simulation values: all (`limit` best), one, or those at a place. */
export type SimulationScope =
  | { kind: "ranking"; limit: number }
  | { kind: "corridor"; id: string }
  | { kind: "origin"; id: string }
  | { kind: "destination"; id: string }

function scopeBody(scope: SimulationScope) {
  switch (scope.kind) {
    case "ranking":
      return { limit: scope.limit, include_details: false }
    case "corridor":
      return { corridors: [scope.id], include_details: true }
    case "origin":
      return { origin: scope.id, include_details: false }
    case "destination":
      return { destination: scope.id, include_details: false }
  }
}

/** Why a market's published price was held back from the ranking. */
export type PriceIssue =
  | { kind: "stale"; price: number; unchanged_days: number }
  | { kind: "outlier"; price: number; deviation_pct: number; median: number }

export interface SkippedCorridor {
  corridor_id: string
  reason: string
  price_issue?: PriceIssue
}

/** One corridor at one departure hour (`POST /simulations/departures`). */
export interface DepartureCorridor {
  corridor_id: string
  net_per_kg: number
  arrives_at: string | null
  wait_h: number
  rain_delay_min: number
  peak_discount_pct: number
  spoilage_pct: number
  effective_grade: string
}

export interface DepartureOption {
  /** Local (WIB) `YYYY-MM-DDTHH:MM`. */
  departs_at: string
  /** Best first; empty when nothing could be priced. */
  corridors: DepartureCorridor[]
}

export interface DepartureSweep {
  variant: string
  qty_kg: number
  as_of: string
  window_tolerance_pct: number
  options: DepartureOption[]
  best_window: {
    starts_at: string
    ends_at: string
    best_departs_at: string
    best_corridor_id: string
    net_per_kg: number
  } | null
}

export interface MarketPrice {
  source: string
  location: {
    level: "market" | "regency" | "province"
    source_ref: string
    name: string
    region_code: string | null
    province: string | null
    market_type: string | null
  }
  commodity: string
  variant: string
  chain_level: "farmgate" | "wholesale" | "retail"
  price: number
  unit: string
  observed_on: string
  last_seen_at: string
}

export interface LatestMarketPrice extends MarketPrice {
  freshness: {
    age_days: number
    unchanged_since: string
    unchanged_days: number
  }
}

export interface FeedEvent {
  kind: "price_move"
  price: MarketPrice
  previous_price: number
  previous_on: string
  change_pct: number
}

export interface SourceFreshness {
  source: string
  latest_observed_on: string
  last_recorded_at: string
  age_days: number
}

export interface Feed {
  as_of: string
  window_days: number
  min_change_pct: number
  sources: SourceFreshness[]
  events: FeedEvent[]
}

export class ApiError extends Error {
  readonly status: number

  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/v1${path}`, {
    ...init,
    headers: { Accept: "application/json", ...init?.headers },
  })
  if (!response.ok) {
    throw new ApiError(response.status, `${path}: HTTP ${response.status}`)
  }
  return (await response.json()) as T
}

const query = (params: Record<string, string | number>) =>
  new URLSearchParams(
    Object.entries(params).map(([k, v]) => [k, String(v)])
  ).toString()

export const api = {
  nodes: () => request<NetworkNode[]>("/nodes"),
  corridors: () => request<CorridorFeature[]>("/corridors/geometry"),
  segments: () => request<SegmentFeature[]>("/segments/geometry"),
  /** The road one corridor takes (the overview segments can follow a neighbour's road). */
  corridorSegments: (id: string, signal?: AbortSignal) =>
    request<SegmentFeature[]>(`/corridors/${encodeURIComponent(id)}/segments`, {
      signal,
    }),
  /** `departsAt` is local (WIB) `YYYY-MM-DDTHH:MM`. */
  /** Rankings come without legs (they are most of the response); one corridor with them. */
  simulate: (
    departsAt: string,
    qtyKg: number,
    scope: SimulationScope,
    signal?: AbortSignal
  ) =>
    request<Simulation>("/simulations", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        commodity: "red_chili",
        grade: "A",
        qty_kg: qtyKg,
        departs_at: `${departsAt}:00`,
        ...scopeBody(scope),
      }),
      signal,
    }),
  /** Producing areas for a point, cheapest per usable kg first; or markets from it. */
  pointTrip: <M extends PointMode>(
    mode: M,
    point: { lon: number; lat: number },
    departsAt: string,
    qtyKg: number,
    limits: TripLimits,
    signal?: AbortSignal
  ) =>
    request<M extends "supply" ? Sourcing : Selling>(
      mode === "supply" ? "/simulations/sourcing" : "/simulations/selling",
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          commodity: "red_chili",
          grade: "A",
          qty_kg: qtyKg,
          point,
          departs_at: `${departsAt}:00`,
          max_hours: limits.maxHours,
          max_spoilage_pct: limits.maxSpoilagePct,
        }),
        signal,
      }
    ),
  /** Every hourly departure over the next 24 hours. */
  departures: (qtyKg: number, signal?: AbortSignal) =>
    request<DepartureSweep>("/simulations/departures", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        commodity: "red_chili",
        grade: "A",
        qty_kg: qtyKg,
        // The planner only shows each hour's best corridor.
        top: 1,
      }),
      signal,
    }),
  anomalies: () =>
    request<Anomalies>(
      `/anomalies?${query({ commodity: "red_chili", limit: 30 })}`
    ),
  feed: () =>
    request<Feed>(
      `/feed?${query({ commodity: "red_chili", window_days: 7, min_change_pct: 10, limit: 40 })}`
    ),
}
