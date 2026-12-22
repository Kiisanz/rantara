import { StrictMode, useState } from "react"
import { createRoot } from "react-dom/client"

import { showTruncatedTitles } from "@/lib/truncation-titles"

import "./index.css"
import { withDetails } from "@/lib/routes"
import { RouteMap } from "@/components/route-map"
import {
  DEFAULT_QTY_KG,
  useDepartures,
  useCorridorSegments,
  useRankedRoutes,
  useRouteDetail,
  useRantaraData,
  useSimulation,
} from "@/hooks/use-rantara-data"
import { hourLabel } from "@/lib/departures"
import { formatRupiah } from "@/lib/format"

/**
 * Embeddable route map: <iframe src="https://…/embed.html?depart=5" width="100%" height="420">.
 * Shows the best route for the next departure at that hour (or the best departure of the
 * next day without `depart`); the full app is one tap away.
 */
function Embed() {
  const params = new URLSearchParams(window.location.search)
  const requested = params.get("depart")
  const hour = requested === null ? null : Number(requested)
  const { state } = useRantaraData({ feed: false })
  const refreshKey = state.status === "ready" ? state.data.loadedAt : null
  const { sweep } = useDepartures(DEFAULT_QTY_KG, refreshKey)
  const departsAt =
    (hour !== null && Number.isInteger(hour)
      ? sweep?.options.find((o) => Number(o.departs_at.slice(11, 13)) === hour)
          ?.departs_at
      : undefined) ??
    sweep?.best_window?.best_departs_at ??
    null
  const { simulation } = useSimulation(departsAt, DEFAULT_QTY_KG, refreshKey)
  const ranked = useRankedRoutes(simulation)
  const [picked, setPicked] = useState<string | null>(null)
  const rankedRoutes = ranked?.routes ?? []
  const best = rankedRoutes.find((r) => r.id === picked) ?? rankedRoutes[0]
  const detail = useRouteDetail(
    best?.id ?? null,
    departsAt,
    DEFAULT_QTY_KG,
    refreshKey
  )
  const selectedSegments = useCorridorSegments(best?.id ?? null)
  const routes = rankedRoutes.map((route) => withDetails(route, detail))
  const selected = routes.find((r) => r.id === best?.id)

  return (
    <main className="rt-app rt-app--embed">
      {state.status === "ready" && (
        <RouteMap
          nodes={state.data.nodes}
          segments={state.data.segments}
          selectedSegments={selectedSegments}
          routes={routes}
          selectedId={selected?.id ?? null}
          onSelect={setPicked}
          padding={{ top: 40, right: 110, bottom: 110, left: 40 }}
          compact
        />
      )}
      <a
        className="rt-glass rt-embed-chip"
        href="/peta"
        target="_blank"
        rel="noopener"
      >
        {selected ? (
          <>
            <span className="rt-eyebrow">
              {selected.rank === 1 ? "Rute terbaik" : `Rute #${selected.rank}`}{" "}
              · berangkat {departsAt ? hourLabel(departsAt) : ""}
            </span>
            <span className="flex items-baseline justify-between gap-3">
              <span className="truncate font-medium">
                {selected.originName} → {selected.destinationName}
              </span>
              <span className="rt-figure text-positive">
                {formatRupiah(selected.netPerKg)}/kg
              </span>
            </span>
          </>
        ) : (
          <span className="text-sm text-muted-foreground">
            {state.status === "error"
              ? "Data belum bisa dimuat"
              : "Memuat rute…"}
          </span>
        )}
        <span className="text-xs text-muted-foreground">
          Rantara · buka peta lengkap ↗
        </span>
      </a>
    </main>
  )
}

showTruncatedTitles()

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Embed />
  </StrictMode>
)
