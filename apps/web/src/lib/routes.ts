import type { Leg, MarketQuote, PriceBasis, RainBand, Simulation } from "./api"

/** A corridor as ranked by the API, flattened for display. */
export interface RankedRoute {
  id: string
  name: string
  originId: string
  originName: string
  destinationId: string
  destinationName: string
  distanceKm: number
  /** Driving time, without any wait at the market. */
  travelMin: number
  /** Local departure and arrival, `HH.MM`, when the departure hour is known. */
  departsAt: string | null
  arrivesAt: string | null
  /** Market unloading hours, `HH.MM–HH.MM`. */
  unloadingWindow: string | null
  /** Hours parked at the market before unloading opens. */
  waitH: number
  /** Main trading hours, `02.00–06.00`, when known (estimate). */
  peakWindow: string | null
  hoursLate: number
  peakDiscountPct: number
  /** Price lost to selling after the trading hours, per kg. */
  peakDiscountPerKg: number
  /** Air temperature range over the driven legs, and whether it is forecast. */
  tempMin: number
  tempMax: number
  tempForecast: boolean
  grade: string
  /** Node ids along the route, origin first (segment ids are `from|to`). */
  path: string[]
  /** Driven segments in order, with the air temperature when passed; empty until the route's
   * details are loaded (`withDetails`). */
  legs: { segmentId: string; tempC: number; rain: RainBand }[]
  /** Driving time added by rain, minutes, and the heaviest rain on the way. */
  rainDelayMin: number
  rain: RainBand
  spoilagePct: number
  wholesalePrice: number
  /** Price lost to spoilage and rejects (not to a late sale), per kg. */
  lossPerKg: number
  /** Freight (distance, toll, climb), queue and handling, per kg. */
  costPerKg: number
  distanceCostPerKg: number
  tollPerKg: number
  climbPerKg: number
  ascentM: number
  netPerKg: number
  /** Net value over the origin's farmgate price, in percent. */
  upliftPct: number | null
  rank: number
  priceDate: string
  /** The published prices standing for the destination and the origin. */
  destinationPrice: PriceBasis
  farmgatePrice: PriceBasis | null
  /** Load the costs are spread over (the simulation's quantity). */
  qtyKg: number
  /** Every leg, driven and waiting, in order; empty until the details are loaded. */
  timeline: Leg[]
}

/**
 * The ranking, then any other routes known (a place's, the one in view), each once. The
 * ranking holds the overall best, so everything appended ranks below it: order is kept.
 */
export function mergeRoutes(
  ranked: RankedRoute[],
  ...more: (RankedRoute[] | RankedRoute | undefined)[]
): RankedRoute[] {
  const seen = new Set(ranked.map((route) => route.id))
  const merged = [...ranked]
  for (const route of more.flat()) {
    if (route && !seen.has(route.id)) {
      seen.add(route.id)
      merged.push(route)
    }
  }
  return merged
}

/** `route` with the legs and timeline of its detailed simulation (same departure and load). */
export function withDetails(
  route: RankedRoute,
  detail: RankedRoute | undefined
): RankedRoute {
  return detail && detail.id === route.id
    ? { ...route, legs: detail.legs, timeline: detail.timeline }
    : route
}

/**
 * The API values each corridor with the newest published prices standing for its ends
 * (`POST /simulations`); this only reshapes the ranking. By construction
 * net = wholesale − losses − costs, so losses per kg are what remains.
 */
export function rankRoutes(simulation: Simulation): {
  routes: RankedRoute[]
  farmgate?: PriceBasis
} {
  const routes = simulation.ranked.map((evaluation, index): RankedRoute => {
    const wholesale = evaluation.destination_price.price
    const drives = evaluation.legs.filter((leg) => leg.kind === "drive")
    const perKg = (value: number) => value / simulation.qty_kg
    const costPerKg =
      (evaluation.freight_cost +
        evaluation.queue_cost +
        evaluation.handling_cost) /
      simulation.qty_kg
    return {
      id: evaluation.corridor_id,
      name: evaluation.corridor_name,
      originId: evaluation.origin_id,
      originName: evaluation.origin_name.replace(" Production Area", ""),
      destinationId: evaluation.destination_id,
      destinationName: shortMarketName(evaluation.destination_name),
      distanceKm: evaluation.distance_km,
      travelMin: Math.round(evaluation.drive_h * 60),
      departsAt: clock(evaluation.departs_at),
      arrivesAt: clock(evaluation.arrives_at),
      unloadingWindow:
        evaluation.unloading_window?.replaceAll(":", ".").replace("-", "–") ??
        null,
      waitH: evaluation.wait_h,
      peakWindow:
        evaluation.peak_window?.replaceAll(":", ".").replace("-", "–") ?? null,
      hoursLate: evaluation.hours_late,
      peakDiscountPct: evaluation.peak_discount_pct,
      peakDiscountPerKg: perKg(evaluation.peak_discount_value),
      tempMin: evaluation.temp_min_c,
      tempMax: evaluation.temp_max_c,
      tempForecast: evaluation.temp_forecast,
      path: evaluation.path,
      grade: evaluation.effective_grade,
      legs: drives.map((leg) => ({
        segmentId: `${leg.from_node}|${leg.to_node}`,
        tempC: leg.temp_c,
        rain: leg.rain,
      })),
      rainDelayMin: evaluation.rain_delay_min,
      rain: evaluation.rain,
      spoilagePct: evaluation.spoilage_pct,
      wholesalePrice: wholesale,
      lossPerKg:
        wholesale -
        evaluation.net_per_kg -
        costPerKg -
        perKg(evaluation.peak_discount_value),
      costPerKg,
      distanceCostPerKg: perKg(evaluation.distance_cost),
      tollPerKg: perKg(evaluation.toll_cost),
      climbPerKg: perKg(evaluation.climb_cost),
      ascentM: evaluation.ascent_m,
      netPerKg: evaluation.net_per_kg,
      upliftPct: evaluation.uplift_pct,
      rank: index + 1,
      priceDate: evaluation.destination_price.observed_on,
      destinationPrice: evaluation.destination_price,
      farmgatePrice: evaluation.origin_farmgate_price,
      timeline: evaluation.legs,
      qtyKg: simulation.qty_kg,
    }
  })
  return {
    routes,
    farmgate: simulation.ranked[0]?.origin_farmgate_price ?? undefined,
  }
}

const RAIN_ORDER: RainBand[] = ["none", "light", "moderate", "heavy"]

export function heaviest(bands: RainBand[]): RainBand {
  return bands.reduce<RainBand>(
    (max, band) =>
      RAIN_ORDER.indexOf(band) > RAIN_ORDER.indexOf(max) ? band : max,
    "none"
  )
}

/** `2026-12-22T06:45` → `06.45`. */
export function clock(localTime: string | null): string | null {
  return localTime ? localTime.slice(11, 16).replace(":", ".") : null
}

/** Unloading hours per destination market, as `HH.MM–HH.MM`. */
export function marketWindows(markets: MarketQuote[]): Map<string, string> {
  return new Map(
    markets.flatMap((market) =>
      market.unloading_window
        ? [
            [
              market.node_id,
              market.unloading_window.replaceAll(":", ".").replace("-", "–"),
            ] as const,
          ]
        : []
    )
  )
}

/** Wholesale price per destination market, as used in the ranking; held-back ones left out. */
export function marketPrices(markets: MarketQuote[]): Map<string, number> {
  return new Map(
    markets.flatMap((market) =>
      market.price != null && !market.price_issue
        ? [[market.node_id, market.price] as const]
        : []
    )
  )
}

export function shortMarketName(name: string): string {
  // Seed names are English ("Johar Market (Semarang)"); the UI shows the place alone.
  return name.replace(/ (Wholesale )?Market\b/, "").replace("Pasar Induk ", "")
}
