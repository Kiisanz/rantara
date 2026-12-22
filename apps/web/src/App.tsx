import type * as maplibregl from "maplibre-gl"
import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react"

import { AnomalyPill } from "@/components/anomaly-pill"
import { BottomSheet } from "@/components/bottom-sheet"
import { MapControls } from "@/components/map-controls"
import { PlaceBody, PlaceSummary, routesAt } from "@/components/place-detail"
import { PointBody, PointSummary, pointOptions } from "@/components/point-panel"
import { RouteBody, RouteSummary } from "@/components/route-detail"
import { mergeRoutes, withDetails } from "@/lib/routes"
import { ViewBar } from "@/components/view-bar"
import {
  PanelDetails,
  PanelFooter,
  PanelHeader,
  PanelSummary,
  TripBody,
  TripTop,
  type PanelProps,
  type PanelTab,
} from "@/components/route-panel"
import {
  RouteMap,
  type MapPadding,
  type PointTripLine,
} from "@/components/route-map"
import { TemperatureLegend } from "@/components/temperature-legend"
import { ScrollArea } from "@/components/ui/scroll-area"
import { useMediaQuery } from "@/hooks/use-media-query"
import { useNow } from "@/hooks/use-now"
import {
  DEFAULT_QTY_KG,
  useDepartures,
  useCorridorSegments,
  usePlaceRoutes,
  usePointTrip,
  useRankedRoutes,
  useRouteDetail,
  useRantaraData,
  useSimulation,
} from "@/hooks/use-rantara-data"
import { hourLabel } from "@/lib/departures"
import type { PointMode, TripLimits } from "@/lib/api"
import type { PanelView } from "@/lib/view"

const DESKTOP_PANEL = 400
const ALERT_DISMISSED_KEY = "rantara:anomaly-alert-dismissed"

export function App() {
  const { state } = useRantaraData()
  const [qtyKg, setQtyKg] = useState(DEFAULT_QTY_KG)
  const [departPick, setDepartPick] = useState<string | null>(null)
  const refreshKey = state.status === "ready" ? state.data.loadedAt : null
  const { sweep } = useDepartures(qtyKg, refreshKey)
  // The reader's pick while it is still offered, else the best departure.
  const departsAt =
    (departPick && sweep?.options.some((o) => o.departs_at === departPick)
      ? departPick
      : null) ??
    sweep?.best_window?.best_departs_at ??
    sweep?.options[0]?.departs_at ??
    null
  const { simulation, loading: stale } = useSimulation(
    departsAt,
    qtyKg,
    refreshKey
  )
  const [picked, setPicked] = useState<string | null>(null)
  const [map, setMap] = useState<maplibregl.Map | null>(null)
  const [recenterKey, setRecenterKey] = useState(0)
  const [sheetHeight, setSheetHeight] = useState(240)
  const desktop = useMediaQuery("(min-width: 768px)")
  const now = useNow()
  // Markers only need the minute; avoid rebuilding them on every clock tick.
  const minute = Math.floor(now.getTime() / 60000)
  const mapNow = useMemo(() => new Date(minute * 60000), [minute])
  const ranked = useRankedRoutes(simulation)
  const [tab, setTab] = useState<PanelTab>("routes")
  const [expandKey, setExpandKey] = useState(0)
  const [alertDismissed, setAlertDismissed] = useState(
    () => sessionStorage.getItem(ALERT_DISMISSED_KEY) === "1"
  )
  const anomalies =
    state.status === "ready" ? (state.data.anomalies?.anomalies ?? []) : []
  const openAnomalies = () => {
    setView({ kind: "home" })
    setTab("changes")
    setExpandKey((k) => k + 1)
    // After the tab renders: bring the list into view.
    window.setTimeout(
      () =>
        document
          .getElementById("anomalies-title")
          ?.scrollIntoView({ block: "start", behavior: "smooth" }),
      80
    )
  }
  const dismissAlert = () => {
    sessionStorage.setItem(ALERT_DISMISSED_KEY, "1")
    setAlertDismissed(true)
  }
  const alert = (placement: "map" | "sheet") =>
    alertDismissed ? null : (
      <AnomalyPill
        anomalies={anomalies}
        onOpen={openAnomalies}
        onDismiss={dismissAlert}
        placement={placement}
      />
    )

  const rankedRoutes = useMemo(() => ranked?.routes ?? [], [ranked])
  const nodes = state.status === "ready" ? state.data.nodes : []
  const [view, setView] = useState<PanelView>({ kind: "home" })
  const place =
    view.kind === "place" ? nodes.find((n) => n.id === view.id) : undefined
  // The ranking holds only the best corridors: a place loads every corridor at it.
  const placeRoutes = usePlaceRoutes(place, departsAt, qtyKg, refreshKey)
  // A point picked on the map: sources for it (supply) or markets from it (sell).
  const [pointMode, setPointMode] = useState<PointMode>("supply")
  const [pointLimits, setPointLimits] = useState<TripLimits>({})
  const [pointPick, setPointPick] = useState<string | null>(null)
  const point = useMemo(
    () => (view.kind === "point" ? { lon: view.lon, lat: view.lat } : null),
    [view]
  )
  const pointTrip = usePointTrip(
    pointMode,
    point,
    departsAt,
    qtyKg,
    pointLimits,
    refreshKey
  )
  const pointChoices = pointOptions(pointTrip.result)
  const pointChoice =
    pointChoices.find((o) => o.id === pointPick) ?? pointChoices[0]
  // The map shows the route in view; for a place, its best route; else the reader's pick.
  const selectedId =
    view.kind === "point"
      ? null
      : view.kind === "route"
        ? view.id
        : place
          ? (routesAt(place, placeRoutes ?? rankedRoutes)[0]?.id ?? null)
          : rankedRoutes.some((r) => r.id === picked)
            ? picked
            : (rankedRoutes[0]?.id ?? null)
  // The ranking comes without legs: the selected route's timeline and weather load apart.
  const detail = useRouteDetail(selectedId, departsAt, qtyKg, refreshKey)
  const selectedSegments = useCorridorSegments(
    point ? (pointChoice?.corridorId ?? null) : selectedId
  )
  const pointLine: PointTripLine | null = useMemo(
    () =>
      point
        ? {
            point: [point.lon, point.lat],
            path: pointChoice?.path ?? [],
            accessNodeId: pointChoice?.access.node_id ?? null,
          }
        : null,
    // The line changes with the chosen option, not with every new array of options.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [point, pointChoice?.id, pointChoice?.access.node_id, pointTrip.result]
  )
  const routes = useMemo(
    () =>
      mergeRoutes(rankedRoutes, placeRoutes, detail).map((route) =>
        withDetails(route, detail)
      ),
    [rankedRoutes, placeRoutes, detail]
  )
  const viewRoute =
    view.kind === "route" ? routes.find((r) => r.id === view.id) : undefined
  const selected = routes.find((r) => r.id === selectedId)

  const openView = (next: PanelView) => {
    setView(next)
    if (next.kind === "route") setPicked(next.id)
    if (next.kind !== "home") setExpandKey((k) => k + 1)
  }
  const openRoute = (id: string) => openView({ kind: "route", id })
  const openPlace = (id: string) => openView({ kind: "place", id })
  const openPoint = useCallback((lon: number, lat: number) => {
    setPointPick(null)
    setView({ kind: "point", lon, lat })
    setExpandKey((k) => k + 1)
  }, [])
  const goHome = () => setView({ kind: "home" })
  useEffect(() => {
    const onKey = (event: KeyboardEvent) =>
      event.key === "Escape" && setView({ kind: "home" })
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [])

  // The map is padded so routes are never hidden under the panel. On phones it follows the
  // sheet once a drag settles (debounced), not on every frame.
  const [settledSheet, setSettledSheet] = useState(sheetHeight)
  useEffect(() => {
    const timer = window.setTimeout(() => setSettledSheet(sheetHeight), 250)
    return () => window.clearTimeout(timer)
  }, [sheetHeight])
  const padding: MapPadding = useMemo(
    () =>
      desktop
        ? { top: 96, right: 88, bottom: 64, left: DESKTOP_PANEL + 56 }
        : {
            top: 110,
            right: 110,
            bottom: Math.min(settledSheet, window.innerHeight * 0.5) + 24,
            left: 40,
          },
    [desktop, settledSheet]
  )

  const onSheetHeight = useCallback(
    (height: number) => setSheetHeight(height),
    []
  )
  const selectDepart = (next: string) => {
    setDepartPick(next)
    setPicked(null)
  }

  const panel: PanelProps = {
    state,
    ranked,
    sweep,
    departsAt,
    onDepartChange: selectDepart,
    qtyKg,
    onQtyChange: setQtyKg,
    stale,
    onOpenTrip: () => openView({ kind: "trip" }),
    selectedId,
    onSelect: openRoute,
    now,
    tab,
    onTabChange: setTab,
  }

  const viewKey =
    view.kind === "home" || view.kind === "trip"
      ? view.kind
      : view.kind === "point"
        ? "point"
        : `${view.kind}:${view.id}`
  const anomalyList =
    state.status === "ready" ? (state.data.anomalies?.anomalies ?? []) : []
  let top: ReactNode
  let body: ReactNode
  if (point) {
    const pointPanel = {
      point,
      mode: pointMode,
      onModeChange: (mode: PointMode) => {
        setPointMode(mode)
        setPointPick(null)
      },
      limits: pointLimits,
      onLimitsChange: setPointLimits,
      result: pointTrip.result,
      error: pointTrip.error,
      loading: pointTrip.loading,
      selectedId: pointChoice?.id ?? null,
      onSelect: setPointPick,
    }
    top = (
      <>
        <ViewBar kind="Titik" onBack={goHome} />
        <PointSummary {...pointPanel} />
      </>
    )
    body = <PointBody {...pointPanel} />
  } else if (view.kind === "trip") {
    top = (
      <>
        <ViewBar kind="Perjalanan" onBack={goHome} />
        <TripTop {...panel} />
      </>
    )
    body = <TripBody {...panel} />
  } else if (viewRoute) {
    top = (
      <>
        <ViewBar kind="Rute" onBack={goHome} />
        <RouteSummary route={viewRoute} total={routes.length} />
      </>
    )
    body = <RouteBody route={viewRoute} nodes={nodes} onPlace={openPlace} />
  } else if (place) {
    top = (
      <>
        <ViewBar kind="Tempat" onBack={goHome} />
        <PlaceSummary
          node={place}
          routes={routes}
          now={now}
          onRoute={openRoute}
        />
      </>
    )
    body = (
      <PlaceBody
        node={place}
        routes={routes}
        quote={simulation?.markets.find((m) => m.node_id === place.id)}
        anomalies={anomalyList}
        now={now}
        onRoute={openRoute}
      />
    )
  } else {
    top = (
      <>
        <PanelHeader state={state} now={now} />
        {!desktop && alert("sheet")}
        <PanelSummary {...panel} />
      </>
    )
    body = (
      <>
        <PanelDetails {...panel} />
        <PanelFooter />
      </>
    )
  }

  return (
    <main className="rt-app">
      {state.status === "ready" && (
        <RouteMap
          nodes={state.data.nodes}
          segments={state.data.segments}
          selectedSegments={selectedSegments}
          markets={simulation?.markets}
          routes={routes}
          selectedId={selectedId}
          onSelect={openRoute}
          onSelectPlace={openPlace}
          focusRouteId={
            view.kind === "home" || view.kind === "point" ? null : selectedId
          }
          onPickPoint={openPoint}
          pointTrip={pointLine}
          padding={padding}
          recenterKey={recenterKey}
          onReady={setMap}
          now={mapNow}
        />
      )}
      {selected && !point && (
        <TemperatureLegend
          depart={departsAt ? hourLabel(departsAt) : ""}
          forecast={selected.legs.length > 0 && selected.tempForecast}
          rain={selected.rain !== "none"}
        />
      )}
      {desktop && alert("map")}
      <MapControls map={map} onRecenter={() => setRecenterKey((k) => k + 1)} />

      {desktop ? (
        <aside
          className="rt-glass rt-sidebar"
          aria-label="Rute dan perubahan harga"
        >
          <ScrollArea key={viewKey} className="h-full">
            <div className="rt-view-enter flex flex-col gap-5 p-5">
              {top}
              {body}
            </div>
          </ScrollArea>
        </aside>
      ) : (
        <BottomSheet
          label="Rute dan perubahan harga"
          onVisibleHeightChange={onSheetHeight}
          expandKey={expandKey}
          peek={
            <div
              key={viewKey}
              className="rt-view-enter flex flex-col gap-4 px-5 pb-2"
            >
              {top}
            </div>
          }
        >
          <div key={viewKey} className="flex flex-col gap-5 px-5 pt-2 pb-10">
            {body}
          </div>
        </BottomSheet>
      )}
    </main>
  )
}

export default App
