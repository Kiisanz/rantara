import * as maplibregl from "maplibre-gl"
import type {
  GeoJSONSource,
  LngLatBoundsLike,
  MapMouseEvent,
} from "maplibre-gl"
import type { FeatureCollection } from "geojson"
import "maplibre-gl/dist/maplibre-gl.css"
// MapLibre resolves its worker next to its own module, which a production bundle does not
// copy; hand it the emitted URL instead (dev serves it from node_modules either way).
import workerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?url"
import { useEffect, useMemo, useRef, useState } from "react"

maplibregl.setWorkerUrl(workerUrl)

import type { MarketQuote, NetworkNode, SegmentFeature } from "@/lib/api"
import { RAIN_NAMES, formatRupiah } from "@/lib/format"
import { palette, tempScale } from "@/lib/palette"
import type { RankedRoute } from "@/lib/routes"
import { marketPrices, marketWindows, shortMarketName } from "@/lib/routes"
import { unloadingStatus } from "@/lib/schedule"

const STYLE_URL = "https://tiles.openfreemap.org/styles/dark"
/** Line color by the temperature when the segment is passed. */
const TEMP_COLOR = [
  "interpolate",
  ["linear"],
  ["get", "temp"],
  ...tempScale.flat(),
] as unknown as maplibregl.ExpressionSpecification

/** Nodes whose label goes to the left of the dot, to keep neighbours apart. */
const LABEL_LEFT = new Set(["caringin", "cianjur"])

export interface MapPadding {
  top: number
  right: number
  bottom: number
  left: number
}

interface RouteMapProps {
  nodes: NetworkNode[]
  /** Road segments: the network drawn under the routes, and each route's line (its `path`). */
  segments?: SegmentFeature[]
  /** The selected route's own road (`GET /corridors/{id}/segments`), when loaded. */
  selectedSegments?: SegmentFeature[]
  /** Market prices and hours for the pins. */
  markets?: MarketQuote[]
  routes: RankedRoute[]
  selectedId: string | null
  onSelect: (id: string) => void
  /** Markers open their place; without this they select the place's best route. */
  onSelectPlace?: (id: string) => void
  /** Fit this route instead of the whole network (re-fit when it changes). */
  focusRouteId?: string | null
  padding: MapPadding
  /** Increment to fit the whole network again. */
  recenterKey?: number
  interactive?: boolean
  /** Small embeds: label only the selected route's ends, without prices or hubs. */
  compact?: boolean
  onReady?: (map: maplibregl.Map) => void
  /** Current time, for market unloading status (minute precision is enough). */
  now?: Date
  /** Picking a spot off the routes (a factory, a farm). */
  onPickPoint?: (lon: number, lat: number) => void
  /** A picked point and, when one is chosen, the trip to or from it. */
  pointTrip?: PointTripLine | null
}

/** What the map draws for a picked point. */
export interface PointTripLine {
  point: [number, number]
  /** Node ids along the network part, in driving order; empty without a chosen option. */
  path: string[]
  /** Where the trip joins the network; the stretch to the point is drawn dashed. */
  accessNodeId: string | null
}

export function RouteMap({
  nodes,
  segments = [],
  selectedSegments,
  markets = [],
  routes,
  selectedId,
  onSelect,
  onSelectPlace,
  focusRouteId = null,
  padding,
  recenterKey = 0,
  interactive = true,
  compact = false,
  onReady,
  now,
  onPickPoint,
  pointTrip = null,
}: RouteMapProps) {
  const container = useRef<HTMLDivElement>(null)
  const mapRef = useRef<maplibregl.Map | null>(null)
  const loaded = useRef(false)
  const [ready, setReady] = useState(false)
  const markers = useRef<maplibregl.Marker[]>([])
  const rainMarkers = useRef<maplibregl.Marker[]>([])
  const pointMarker = useRef<maplibregl.Marker | null>(null)
  const onPickPointRef = useRef(onPickPoint)
  const onSelectRef = useRef(onSelect)
  const onSelectPlaceRef = useRef(onSelectPlace)
  const routesRef = useRef(routes)
  const segmentLines = useMemo(
    () => new Map(segments.map((s) => [s.id, s.geometry.coordinates])),
    [segments]
  )
  // The selected route over its own road where loaded; the overview segments meanwhile.
  const selectedLines = useMemo(
    () =>
      selectedSegments
        ? new Map(selectedSegments.map((s) => [s.id, s.geometry.coordinates]))
        : segmentLines,
    [selectedSegments, segmentLines]
  )
  useEffect(() => {
    onSelectRef.current = onSelect
    onSelectPlaceRef.current = onSelectPlace
    routesRef.current = routes
  }, [onSelect, onSelectPlace, routes])
  useEffect(() => {
    onPickPointRef.current = onPickPoint
  }, [onPickPoint])

  const bounds = (): LngLatBoundsLike | null => {
    const focused = routes.find((r) => r.id === focusRouteId)
    const points = focused
      ? routeLines(
          focused,
          focused.id === selectedId ? selectedLines : segmentLines
        ).flat()
      : segments.flatMap((s) => s.geometry.coordinates)
    if (!points.length) return null
    const lons = points.map((p) => p[0])
    const lats = points.map((p) => p[1])
    return [
      [Math.min(...lons), Math.min(...lats)],
      [Math.max(...lons), Math.max(...lats)],
    ]
  }

  // Create the map once.
  useEffect(() => {
    if (!container.current) return
    const map = new maplibregl.Map({
      container: container.current,
      style: STYLE_URL,
      bounds: bounds() ?? [106.7, -7.3, 108.0, -6.2],
      fitBoundsOptions: { padding },
      attributionControl: { compact: true },
      interactive,
      dragRotate: false,
      pitchWithRotate: false,
    })
    map.touchZoomRotate.disableRotation()
    mapRef.current = map
    if (import.meta.env.DEV)
      (window as unknown as { __rantaraMap?: maplibregl.Map }).__rantaraMap =
        map

    map.on("load", () => {
      map.addSource("network", { type: "geojson", data: emptyCollection() })
      map.addSource("corridors", { type: "geojson", data: emptyCollection() })
      map.addSource("route-temps", { type: "geojson", data: emptyCollection() })
      map.addSource("point-trip", { type: "geojson", data: emptyCollection() })
      map.addLayer({
        id: "corridor-base",
        type: "line",
        source: "network",
        layout: { "line-cap": "round", "line-join": "round" },
        paint: {
          "line-color": palette.corridor,
          "line-width": 2,
          "line-opacity": 0.4,
        },
      })
      // Selected route: a thin dark casing, then each segment in the color of its temperature.
      // Calm on purpose: no glow, no animation.
      map.addLayer({
        id: "corridor-selected",
        type: "line",
        source: "corridors",
        layout: { "line-cap": "round", "line-join": "round" },
        paint: {
          "line-color": palette.halo,
          "line-width": 6,
          "line-opacity": 0.9,
        },
      })
      map.addLayer({
        id: "route-temp",
        type: "line",
        source: "route-temps",
        layout: { "line-cap": "round", "line-join": "round" },
        paint: { "line-color": TEMP_COLOR, "line-width": 3.5 },
      })
      // A picked point's trip: the road part solid, the estimated stretch to the point dashed.
      map.addLayer({
        id: "point-trip-casing",
        type: "line",
        source: "point-trip",
        filter: ["==", ["get", "part"], "road"],
        layout: { "line-cap": "round", "line-join": "round" },
        paint: {
          "line-color": palette.halo,
          "line-width": 6,
          "line-opacity": 0.9,
        },
      })
      map.addLayer({
        id: "point-trip-road",
        type: "line",
        source: "point-trip",
        filter: ["==", ["get", "part"], "road"],
        layout: { "line-cap": "round", "line-join": "round" },
        paint: { "line-color": palette.selected, "line-width": 3.5 },
      })
      map.addLayer({
        id: "point-trip-access",
        type: "line",
        source: "point-trip",
        filter: ["==", ["get", "part"], "access"],
        layout: { "line-cap": "round" },
        paint: {
          "line-color": palette.selected,
          "line-width": 2.5,
          "line-dasharray": [1, 2],
        },
      })
      map.addLayer({
        id: "corridor-hit",
        type: "line",
        source: "network",
        paint: { "line-color": "#000000", "line-width": 22, "line-opacity": 0 },
      })

      if (interactive) {
        // A tap on a ranked route selects it (a road stretch belongs to many corridors: the
        // best-ranked one over it); anywhere else picks a point. Markers handle their own taps.
        map.on("click", (event: MapMouseEvent) => {
          const ids = new Set(
            map
              .queryRenderedFeatures(event.point, { layers: ["corridor-hit"] })
              .map((f) => String(f.properties?.id))
          )
          const best = routesRef.current.find((r) =>
            r.path.some(
              (node, i) => i > 0 && ids.has(`${r.path[i - 1]}|${node}`)
            )
          )
          if (best) onSelectRef.current(best.id)
          else onPickPointRef.current?.(event.lngLat.lng, event.lngLat.lat)
        })
        map.on(
          "mouseenter",
          "corridor-hit",
          () => (map.getCanvas().style.cursor = "pointer")
        )
        map.on(
          "mouseleave",
          "corridor-hit",
          () => (map.getCanvas().style.cursor = "")
        )
      }
      // Start the credits collapsed (the "i" button opens them) so they never cover labels.
      container.current
        ?.querySelector(".maplibregl-compact-show")
        ?.classList.remove("maplibregl-compact-show")
      loaded.current = true
      setReady(true)
      onReady?.(map)
    })

    return () => {
      loaded.current = false
      setReady(false)
      markers.current.forEach((m) => m.remove())
      rainMarkers.current.forEach((m) => m.remove())
      pointMarker.current?.remove()
      map.remove()
      mapRef.current = null
    }
    // The map is created once; later prop changes are applied by the effects below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // Route lines.
  useEffect(() => {
    const map = mapRef.current
    if (!map) return
    if (!ready) return
    const apply = () => {
      const network: FeatureCollection = {
        type: "FeatureCollection",
        features: segments.map((s) => ({
          type: "Feature" as const,
          geometry: s.geometry,
          properties: { id: s.id },
        })),
      }
      ;(map.getSource("network") as GeoJSONSource | undefined)?.setData(network)

      const selected = routes.find((r) => r.id === selectedId)
      const data: FeatureCollection = {
        type: "FeatureCollection",
        features: selected
          ? [
              {
                type: "Feature" as const,
                geometry: {
                  type: "MultiLineString" as const,
                  coordinates: routeLines(selected, selectedLines),
                },
                properties: { id: selected.id },
              },
            ]
          : [],
      }
      ;(map.getSource("corridors") as GeoJSONSource | undefined)?.setData(data)

      const geometry = new Map(
        [...selectedLines].map(([id, coordinates]) => [
          id,
          { type: "LineString" as const, coordinates },
        ])
      )
      const temps: FeatureCollection = {
        type: "FeatureCollection",
        features: (selected?.legs ?? []).flatMap((leg) => {
          const line = geometry.get(leg.segmentId)
          return line
            ? [
                {
                  type: "Feature" as const,
                  geometry: line,
                  properties: { temp: leg.tempC },
                },
              ]
            : []
        }),
      }
      ;(map.getSource("route-temps") as GeoJSONSource | undefined)?.setData(
        temps
      )
    }
    apply()
  }, [ready, segments, segmentLines, selectedLines, routes, selectedId])

  // Node markers: price pills on markets, labelled dots on production areas, small hubs.
  useEffect(() => {
    const map = mapRef.current
    if (!map) return
    markers.current.forEach((m) => m.remove())
    const selected = routes.find((r) => r.id === selectedId)
    const shown = compact
      ? nodes.filter(
          (n) => n.id === selected?.originId || n.id === selected?.destinationId
        )
      : nodes.filter((n) => n.node_type !== "waypoint")
    markers.current = shown.map((node) => {
      const element = markerElement(
        node,
        compact ? new Map() : marketPrices(markets),
        compact || !now ? new Map() : marketWindows(markets),
        now,
        selected,
        interactive
      )
      if (interactive && node.node_type !== "hub") {
        element.addEventListener("click", (event) => {
          event.stopPropagation()
          if (onSelectPlaceRef.current) return onSelectPlaceRef.current(node.id)
          const match = routes.find((r) =>
            node.node_type === "market"
              ? r.destinationId === node.id
              : r.originId === node.id
          )
          if (match) onSelectRef.current(match.id)
        })
      }
      // The dot (14px) sits on the coordinate; the label extends to one side.
      const side = LABEL_LEFT.has(node.id) ? "right" : "left"
      return new maplibregl.Marker(
        node.node_type === "hub"
          ? { element, anchor: "center" }
          : { element, anchor: side, offset: [side === "left" ? -7 : 7, 0] }
      )
        .setLngLat(node.geometry.coordinates)
        .addTo(map)
    })
    // Labels follow the zoom: fewer details far out, and no label drawn over another.
    const elements = markers.current.map((m) => m.getElement())
    const tidy = () => declutter(map, elements)
    const frame = requestAnimationFrame(tidy)
    map.on("moveend", tidy)
    return () => {
      cancelAnimationFrame(frame)
      map.off("moveend", tidy)
    }
  }, [nodes, routes, markets, selectedId, interactive, compact, now])

  // A picked point: its pin, and the chosen trip's road and access stretch.
  useEffect(() => {
    const map = mapRef.current
    if (!map || !ready) return
    pointMarker.current?.remove()
    pointMarker.current = null
    const source = map.getSource("point-trip") as GeoJSONSource | undefined
    if (!pointTrip) {
      source?.setData(emptyCollection())
      return
    }
    const element = document.createElement("span")
    element.className = "rt-point-pin"
    element.setAttribute("role", "img")
    element.setAttribute("aria-label", "Titik dipilih")
    pointMarker.current = new maplibregl.Marker({ element })
      .setLngLat(pointTrip.point)
      .addTo(map)

    const road = pointTrip.path.flatMap((node, i) => {
      const line =
        i > 0 ? selectedLines.get(`${pointTrip.path[i - 1]}|${node}`) : null
      return line ? [line] : []
    })
    const access = nodes.find((n) => n.id === pointTrip.accessNodeId)
    const features: FeatureCollection["features"] = []
    if (road.length)
      features.push({
        type: "Feature",
        geometry: { type: "MultiLineString", coordinates: road },
        properties: { part: "road" },
      })
    if (access)
      features.push({
        type: "Feature",
        geometry: {
          type: "LineString",
          coordinates: [pointTrip.point, access.geometry.coordinates],
        },
        properties: { part: "access" },
      })
    source?.setData({ type: "FeatureCollection", features })
    const points = [pointTrip.point, ...road.flat()]
    if (access) points.push(access.geometry.coordinates)
    if (points.length > 1) {
      const lons = points.map((p) => p[0])
      const lats = points.map((p) => p[1])
      map.fitBounds(
        [
          [Math.min(...lons), Math.min(...lats)],
          [Math.max(...lons), Math.max(...lats)],
        ],
        { padding, maxZoom: 11, duration: 600 }
      )
    }
    // Refit only when the trip itself changes, not on every padding change.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ready, pointTrip, selectedLines, nodes])

  // A small static drop in the middle of each segment of the selected route that meets rain.
  useEffect(() => {
    const map = mapRef.current
    if (!map) return
    rainMarkers.current.forEach((m) => m.remove())
    const selected = routes.find((r) => r.id === selectedId)
    rainMarkers.current = (selected?.legs ?? []).flatMap((leg) => {
      const line = selectedLines.get(leg.segmentId)
      if (leg.rain === "none" || !line?.length) return []
      const element = document.createElement("span")
      element.className = "rt-rain-dot rt-rain-dot--map"
      element.dataset.rain = leg.rain
      element.setAttribute("role", "img")
      element.setAttribute("aria-label", RAIN_NAMES[leg.rain])
      element.title = RAIN_NAMES[leg.rain]
      return [
        new maplibregl.Marker({ element, anchor: "center" })
          .setLngLat(line[Math.floor(line.length / 2)])
          .addTo(map),
      ]
    })
  }, [selectedLines, routes, selectedId])

  // Re-fit when asked or when the panels around the map change size.
  useEffect(() => {
    const map = mapRef.current
    const box = bounds()
    if (!map || !box) return
    map.fitBounds(box, {
      padding,
      duration: window.matchMedia("(prefers-reduced-motion: reduce)").matches
        ? 0
        : 700,
    })
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    recenterKey,
    focusRouteId,
    padding.top,
    padding.right,
    padding.bottom,
    padding.left,
  ])

  // MapLibre's stylesheet sets `position: relative` on its container, so size it from a wrapper.
  return (
    <div className="absolute inset-0" role="region" aria-label="Peta rute">
      <div ref={container} className="size-full" />
    </div>
  )
}

function emptyCollection(): FeatureCollection {
  return { type: "FeatureCollection", features: [] }
}

function markerElement(
  node: NetworkNode,
  prices: Map<string, number>,
  windows: Map<string, string>,
  now: Date | undefined,
  selected: RankedRoute | undefined,
  interactive: boolean
): HTMLElement {
  const onRoute =
    selected?.originId === node.id || selected?.destinationId === node.id
  const wholesalePrice = prices.get(node.id)
  const element = document.createElement(
    interactive && node.node_type !== "hub" ? "button" : "div"
  )
  element.className = `rt-marker rt-marker--${node.node_type}${onRoute ? " is-active" : ""}${
    LABEL_LEFT.has(node.id) ? " rt-marker--left" : ""
  }`

  // Which label wins a collision: the selected route's ends, then markets by price.
  element.dataset.priority = String(
    onRoute
      ? 3e6
      : node.node_type === "market"
        ? 1e6 + (wholesalePrice ?? 0)
        : 0
  )

  if (node.node_type === "hub") {
    element.setAttribute("aria-hidden", "true")
    return element
  }

  const dot = document.createElement("span")
  dot.className = "rt-marker__dot"
  const text = document.createElement("span")
  text.className = "rt-marker__text"
  const name = document.createElement("span")
  name.className = "rt-marker__name"

  if (node.node_type === "market") {
    name.textContent = shortMarketName(node.name)
    text.append(name)
    const wholesale = wholesalePrice
    if (wholesale !== undefined) {
      const price = document.createElement("span")
      price.className = "rt-marker__price"
      price.textContent = formatRupiah(wholesale)
      text.append(price)
    }
    const window = windows.get(node.id)
    const status = window && now ? unloadingStatus(window, now) : undefined
    if (status) {
      const hours = document.createElement("span")
      hours.className = "rt-marker__hours"
      hours.dataset.open = String(status.open)
      hours.textContent = status.text
      text.append(hours)
    }
    element.setAttribute(
      "aria-label",
      [
        name.textContent,
        wholesale !== undefined && `grosir ${formatRupiah(wholesale)} per kg`,
        status?.text,
      ]
        .filter(Boolean)
        .join(", ")
    )
  } else {
    name.textContent = node.name.replace(" Production Area", "")
    text.append(name)
    element.setAttribute("aria-label", `Sentra ${name.textContent}`)
  }
  element.append(dot, text)
  return element
}

/** Zoom from which market labels show their price and unloading hours, not only the name. */
const DETAIL_ZOOM = 8.5

/**
 * Hides each label that would overlap a label of higher priority (dots always stay), and
 * keeps prices and hours for closer zooms. Reads every box in one pass, then writes.
 */
function declutter(map: maplibregl.Map, elements: HTMLElement[]) {
  const container = map.getContainer()
  const detail = map.getZoom() >= DETAIL_ZOOM
  container.dataset.detail = detail ? "full" : "names"
  const labelled = elements
    .filter((element) => element.querySelector(".rt-marker__text"))
    .sort((a, b) => Number(b.dataset.priority) - Number(a.dataset.priority))
  labelled.forEach((element) =>
    element.classList.remove("is-quiet", "is-flipped")
  )
  const boxes = labelled.map((element) =>
    element.querySelector(".rt-marker__text")!.getBoundingClientRect()
  )
  // Market dots always show, so no label may cover one; producer dots are small enough.
  const kept: DOMRect[] = elements
    .filter((element) => element.classList.contains("rt-marker--market"))
    .map((element) =>
      element.querySelector(".rt-marker__dot")!.getBoundingClientRect()
    )
  const gap = 3
  const hits = (box: DOMRect, others: DOMRect[]) =>
    others.some(
      (other) =>
        box.left < other.right + gap &&
        box.right > other.left - gap &&
        box.top < other.bottom + gap &&
        box.bottom > other.top - gap
    )
  // The selected route's ends are always named; they only avoid each other (the second
  // moves its label to the other side of its dot when the two are close together).
  const ends: DOMRect[] = []
  labelled.forEach((element, i) => {
    let box = boxes[i]
    if (element.classList.contains("is-active")) {
      if (hits(box, ends) && !element.classList.contains("rt-marker--left")) {
        element.classList.add("is-flipped")
        box = element.querySelector(".rt-marker__text")!.getBoundingClientRect()
      }
      ends.push(box)
      kept.push(box)
      return
    }
    // Far out, producing areas are named only when on the selected route.
    const minor = !detail && element.classList.contains("rt-marker--producer")
    if (minor || hits(box, kept)) element.classList.add("is-quiet")
    else kept.push(box)
  })
}

/** A route's line, one piece per segment along its `path`. */
function routeLines(
  route: RankedRoute,
  segmentLines: Map<string, [number, number][]>
): [number, number][][] {
  return route.path.flatMap((node, i) => {
    const line = i > 0 ? segmentLines.get(`${route.path[i - 1]}|${node}`) : null
    return line ? [line] : []
  })
}
