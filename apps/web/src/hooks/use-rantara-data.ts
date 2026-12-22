import { useCallback, useEffect, useMemo, useRef, useState } from "react"

import {
  api,
  ApiError,
  type Anomalies,
  type DepartureSweep,
  type Feed,
  type NetworkNode,
  type SegmentFeature,
  type Simulation,
  type PointMode,
  type Selling,
  type SimulationScope,
  type Sourcing,
  type TripLimits,
} from "@/lib/api"
import { rankRoutes } from "@/lib/routes"

/** Default load: one small truck. */
export const DEFAULT_QTY_KG = 1000

/** Prices change at most twice a day; refreshing every 10 minutes keeps an open tab current. */
const REFRESH_MS = 10 * 60 * 1000

interface Snapshot {
  nodes: NetworkNode[]
  segments: SegmentFeature[]
  feed: Feed | null
  anomalies: Anomalies | null
  loadedAt: Date
}

export type LoadState =
  | { status: "loading" }
  | { status: "error"; message: string }
  | { status: "ready"; data: Snapshot }

export function useRantaraData(options: { feed?: boolean } = {}) {
  const withFeed = options.feed ?? true
  const [state, setState] = useState<LoadState>({ status: "loading" })

  const load = useCallback(async () => {
    try {
      const [nodes, segments, feed, anomalies] = await Promise.all([
        api.nodes(),
        api.segments(),
        withFeed ? api.feed() : Promise.resolve(null),
        withFeed ? api.anomalies() : Promise.resolve(null),
      ])
      setState({
        status: "ready",
        data: {
          nodes,
          segments,
          feed,
          anomalies,
          loadedAt: new Date(),
        },
      })
    } catch (error) {
      setState((previous) =>
        // Keep showing the last good data if a refresh fails.
        previous.status === "ready"
          ? previous
          : {
              status: "error",
              message: error instanceof Error ? error.message : String(error),
            }
      )
    }
  }, [withFeed])

  useEffect(() => {
    void load()
    const timer = window.setInterval(() => void load(), REFRESH_MS)
    return () => window.clearInterval(timer)
  }, [load])

  return { state, reload: load }
}

/** Wait this long after the last change (slider drag, typing a load) before fetching. */
const SETTLE_MS = 250

/**
 * The lot valued at every hourly departure over the next day (`POST /simulations/departures`).
 * Refetched when the load changes and with each data refresh (`refreshKey`).
 */
export function useDepartures(qtyKg: number, refreshKey: unknown) {
  const [sweep, setSweep] = useState<DepartureSweep | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    const controller = new AbortController()
    const timer = window.setTimeout(() => {
      api
        .departures(qtyKg, controller.signal)
        .then((next) => {
          setSweep(next)
          setError(null)
        })
        .catch((reason: unknown) => {
          if (controller.signal.aborted) return
          setError(reason instanceof Error ? reason.message : String(reason))
        })
    }, SETTLE_MS)
    return () => {
      window.clearTimeout(timer)
      controller.abort()
    }
  }, [qtyKg, refreshKey])
  return { sweep, error }
}

/** Corridors in the ranking: enough for the list and the map; places load their own. */
export const RANKING_LIMIT = 25

/**
 * The ranking for one departure: the best corridors, without legs, and every market's
 * price. Results are kept per departure and load, so moving back over the slider is
 * instant; while a new one loads the previous one stays on screen (`loading` says so).
 */
export function useSimulation(
  departsAt: string | null,
  qtyKg: number,
  refreshKey: unknown
) {
  return useCachedSimulation(departsAt, qtyKg, refreshKey, {
    kind: "ranking",
    limit: RANKING_LIMIT,
  })
}

/** Every corridor from (production area) or into (market) a place, for its view. */
export function usePlaceRoutes(
  place: NetworkNode | undefined,
  departsAt: string | null,
  qtyKg: number,
  refreshKey: unknown
) {
  const scope: SimulationScope | null =
    place?.node_type === "market"
      ? { kind: "destination", id: place.id }
      : place?.node_type === "producer"
        ? { kind: "origin", id: place.id }
        : null
  const { simulation } = useCachedSimulation(
    scope ? departsAt : null,
    qtyKg,
    refreshKey,
    scope
  )
  return useRankedRoutes(simulation)?.routes
}

/** One corridor's simulation with its legs (timeline, weather per leg), for its details. */
export function useRouteDetail(
  corridor: string | null,
  departsAt: string | null,
  qtyKg: number,
  refreshKey: unknown
) {
  const { simulation } = useCachedSimulation(
    corridor ? departsAt : null,
    qtyKg,
    refreshKey,
    corridor ? { kind: "corridor", id: corridor } : null
  )
  const ranked = useRankedRoutes(simulation)
  return ranked?.routes.find((route) => route.id === corridor)
}

/** The road a corridor takes, segment by segment (keyed `from|to`), for drawing it. */
export function useCorridorSegments(corridor: string | null) {
  const cache = useRef(new Map<string, SegmentFeature[]>())
  const [result, setResult] = useState<{
    id: string
    segments: SegmentFeature[]
  } | null>(null)
  useEffect(() => {
    if (!corridor) return
    const cached = cache.current.get(corridor)
    if (cached) {
      setResult({ id: corridor, segments: cached })
      return
    }
    const controller = new AbortController()
    api
      .corridorSegments(corridor, controller.signal)
      .then((segments) => {
        cache.current.set(corridor, segments)
        setResult({ id: corridor, segments })
      })
      .catch(() => {
        // The overview segments still draw an approximate line.
      })
    return () => controller.abort()
  }, [corridor])
  return result && result.id === corridor ? result.segments : undefined
}

function useCachedSimulation(
  departsAt: string | null,
  qtyKg: number,
  refreshKey: unknown,
  scope: SimulationScope | null
) {
  const cache = useRef(new Map<string, Simulation>())
  const [result, setResult] = useState<{
    key: string
    simulation: Simulation
  } | null>(null)
  const scopeKey = scope ? JSON.stringify(scope) : null
  const key = departsAt && scopeKey ? `${departsAt}|${qtyKg}|${scopeKey}` : null

  // A data refresh may bring new prices or forecasts: start over.
  useEffect(() => {
    cache.current.clear()
  }, [refreshKey])

  useEffect(() => {
    if (!departsAt || !key || !scopeKey) return
    const cached = cache.current.get(key)
    const controller = new AbortController()
    const timer = window.setTimeout(
      () => {
        if (cached) return setResult({ key, simulation: cached })
        api
          .simulate(
            departsAt,
            qtyKg,
            JSON.parse(scopeKey) as SimulationScope,
            controller.signal
          )
          .then((simulation) => {
            cache.current.set(key, simulation)
            setResult({ key, simulation })
          })
          .catch(() => {
            // Keep the last result; the sweep still shows every hour.
          })
      },
      cached ? 0 : SETTLE_MS
    )
    return () => {
      window.clearTimeout(timer)
      controller.abort()
    }
  }, [departsAt, qtyKg, key, scopeKey, refreshKey])

  return {
    simulation: result?.simulation ?? null,
    loading: key !== null && result?.key !== key,
  }
}

export function useRankedRoutes(simulation: Simulation | null) {
  return useMemo(
    () => (simulation ? rankRoutes(simulation) : null),
    [simulation]
  )
}

export type PointTripResult =
  { mode: "supply"; data: Sourcing } | { mode: "sell"; data: Selling }

/**
 * Supply or sell options for a picked point at the chosen departure and load. `error` is the
 * HTTP status when the API refused (400: the point is off the network; 404: nothing reaches).
 */
export function usePointTrip(
  mode: PointMode,
  point: { lon: number; lat: number } | null,
  departsAt: string | null,
  qtyKg: number,
  limits: TripLimits,
  refreshKey: unknown
) {
  const [state, setState] = useState<{
    key: string
    result: PointTripResult | null
    error: number | null
  } | null>(null)
  const key =
    point && departsAt
      ? JSON.stringify([mode, point.lon, point.lat, departsAt, qtyKg, limits])
      : null
  useEffect(() => {
    if (!key || !point || !departsAt) return
    const controller = new AbortController()
    const timer = window.setTimeout(() => {
      api
        .pointTrip(mode, point, departsAt, qtyKg, limits, controller.signal)
        .then((data) =>
          setState({
            key,
            result: { mode, data } as PointTripResult,
            error: null,
          })
        )
        .catch((reason: unknown) => {
          if (controller.signal.aborted) return
          setState({
            key,
            result: null,
            error: reason instanceof ApiError ? reason.status : 0,
          })
        })
    }, SETTLE_MS)
    return () => {
      window.clearTimeout(timer)
      controller.abort()
    }
    // `key` stands for mode, point, departure, load and limits.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, refreshKey])
  return {
    result: state?.key === key ? state.result : null,
    error: state?.key === key ? state.error : null,
    loading: key !== null && state?.key !== key,
  }
}
