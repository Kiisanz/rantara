import {
  AlertCircleIcon,
  ChevronRightIcon,
  ClockIcon,
  MapPinIcon,
} from "lucide-react"

import { BestRoute } from "@/components/best-route"
import { ChangeFeed } from "@/components/change-feed"
import { DeparturePlanner } from "@/components/departure-planner"
import { VehiclePicker } from "@/components/vehicle-picker"
import { RouteList } from "@/components/route-list"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Separator } from "@/components/ui/separator"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import type { LoadState } from "@/hooks/use-rantara-data"
import type { DepartureSweep, PriceBasis } from "@/lib/api"
import { departureInline, inBestWindow } from "@/lib/departures"
import { formatRupiah } from "@/lib/format"
import { cn } from "@/lib/utils"
import { loadLabel } from "@/lib/vehicles"
import { formatAgo, formatDay, formatTimeWib } from "@/lib/format"
import type { RankedRoute } from "@/lib/routes"

export interface PanelProps {
  state: LoadState
  ranked: { routes: RankedRoute[]; farmgate?: PriceBasis } | null
  sweep: DepartureSweep | null
  /** Local (WIB) `YYYY-MM-DDTHH:MM`. */
  departsAt: string | null
  onDepartChange: (departsAt: string) => void
  qtyKg: number
  onQtyChange: (kg: number) => void
  /** The ranking shown is for an earlier departure or load while the new one loads. */
  stale: boolean
  onOpenTrip: () => void
  selectedId: string | null
  onSelect: (id: string) => void
  now: Date
  tab: PanelTab
  onTabChange: (tab: PanelTab) => void
}

export type PanelTab = "routes" | "changes"

/** Header with the clock and data freshness. */
export function PanelHeader({ state, now }: Pick<PanelProps, "state" | "now">) {
  const sources =
    state.status === "ready" ? (state.data.feed?.sources ?? []) : []
  const newest = sources
    .map((s) => s.last_recorded_at)
    .sort()
    .at(-1)
  const day = sources
    .map((s) => s.latest_observed_on)
    .sort()
    .at(-1)
  return (
    <header className="flex items-start justify-between gap-3">
      <div className="flex flex-col">
        <span className="rt-wordmark">Rantara</span>
        <span className="text-xs text-muted-foreground">
          Cabai merah keriting
        </span>
      </div>
      <div className="flex flex-col items-end">
        <time
          className="rt-figure text-sm font-medium"
          dateTime={now.toISOString()}
        >
          {formatTimeWib(now)}
        </time>
        {newest && day && (
          <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
            <span className="rt-live-dot" aria-hidden="true" />
            {formatDay(day)} · {formatAgo(newest, now)}
          </span>
        )}
      </div>
    </header>
  )
}

/** The best route and what it was computed for; visible even when the mobile sheet is collapsed. */
export function PanelSummary({
  ranked,
  sweep,
  departsAt,
  qtyKg,
  now,
  stale,
  onOpenTrip,
}: PanelProps) {
  const best = sweep && departsAt ? inBestWindow(sweep, departsAt) : true
  const selectedNet = sweep?.options.find((o) => o.departs_at === departsAt)
    ?.corridors[0]?.net_per_kg
  const gap =
    sweep?.best_window && selectedNet !== undefined
      ? sweep.best_window.net_per_kg - selectedNet
      : 0
  return (
    <div
      className={cn(
        "flex flex-col gap-3 transition-opacity",
        stale && "opacity-70"
      )}
    >
      <BestRoute route={ranked?.routes[0]} farmgate={ranked?.farmgate} />
      {departsAt && (
        <button type="button" className="rt-trip-row" onClick={onOpenTrip}>
          <ClockIcon aria-hidden="true" className="rt-trip-row__icon" />
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="truncate text-sm font-medium">
              Berangkat {departureInline(departsAt, now)}
            </span>
            <span className="truncate text-xs text-muted-foreground">
              {loadLabel(qtyKg)} ·{" "}
              {best ? (
                <span className="text-positive">waktu terbaik</span>
              ) : (
                `${formatRupiah(gap)}/kg di bawah waktu terbaik`
              )}
            </span>
          </span>
          <span className="text-xs text-muted-foreground">Ubah</span>
          <ChevronRightIcon aria-hidden="true" className="rt-trip-row__icon" />
        </button>
      )}
      <p className="flex items-center gap-2 text-xs text-muted-foreground">
        <MapPinIcon aria-hidden="true" className="size-3.5 shrink-0" />
        Ketuk peta di lokasi pabrik atau kebun untuk melihat sumber pasokan dan
        tempat menjual.
      </p>
    </div>
  )
}

/** Trip settings view: when to leave and which truck; the map and ranking follow live. */
export function TripTop({
  ranked,
  sweep,
  departsAt,
  onDepartChange,
  now,
  stale,
}: PanelProps) {
  const best = ranked?.routes[0]
  return (
    <div className="flex flex-col gap-3">
      <h2 className="text-lg font-semibold tracking-tight">Atur perjalanan</h2>
      {best && (
        <p
          className={cn(
            "text-sm text-muted-foreground transition-opacity",
            stale && "opacity-60"
          )}
        >
          Rute terbaik:{" "}
          <span className="text-foreground">
            {best.originName} → {best.destinationName}
          </span>{" "}
          ·{" "}
          <span className="rt-figure text-positive">
            {formatRupiah(best.netPerKg)}/kg
          </span>
        </p>
      )}
      <DeparturePlanner
        sweep={sweep}
        value={departsAt}
        onChange={onDepartChange}
        now={now}
        loading={stale}
      />
    </div>
  )
}

export function TripBody({ qtyKg, onQtyChange }: PanelProps) {
  return <VehiclePicker value={qtyKg} onChange={onQtyChange} />
}

export function PanelDetails({
  state,
  ranked,
  selectedId,
  onSelect,
  now,
  tab,
  onTabChange,
}: PanelProps) {
  if (state.status === "error") {
    return (
      <Alert variant="destructive">
        <AlertCircleIcon />
        <AlertTitle>Data belum bisa dimuat</AlertTitle>
        <AlertDescription>
          Coba muat ulang halaman sebentar lagi.
        </AlertDescription>
      </Alert>
    )
  }
  const feed = state.status === "ready" ? state.data.feed : null
  return (
    <Tabs
      value={tab}
      onValueChange={(value) => onTabChange(value as PanelTab)}
      className="flex flex-col gap-3"
    >
      <TabsList className="w-full">
        <TabsTrigger value="routes" className="flex-1">
          Peringkat rute
        </TabsTrigger>
        <TabsTrigger value="changes" className="flex-1">
          Perubahan
          {feed && feed.events.length > 0 && (
            <Badge variant="secondary">{feed.events.length}</Badge>
          )}
        </TabsTrigger>
      </TabsList>
      <TabsContent value="routes" className="flex flex-col gap-3">
        {ranked ? (
          <RouteList
            routes={ranked.routes}
            selectedId={selectedId}
            onOpen={onSelect}
          />
        ) : (
          <div className="flex flex-col gap-2">
            {Array.from({ length: 6 }, (_, i) => (
              <Skeleton key={i} className="h-14 w-full" />
            ))}
          </div>
        )}
        <p className="text-xs leading-relaxed text-muted-foreground">
          Bersih per kg = harga grosir di tujuan dikurangi susut, ongkos dan
          antre (grade A, muatan yang dipilih). Pilih rute untuk rinciannya.
        </p>
      </TabsContent>
      <TabsContent value="changes">
        {feed ? (
          <ChangeFeed
            feed={feed}
            anomalies={state.status === "ready" ? state.data.anomalies : null}
            now={now}
          />
        ) : (
          <Skeleton className="h-40 w-full" />
        )}
      </TabsContent>
    </Tabs>
  )
}

export function PanelFooter() {
  return (
    <>
      <Separator />
      <p className="text-xs leading-relaxed text-muted-foreground">
        Sumber harga: PIHPS (Bank Indonesia) dan SP2KP (Kementerian
        Perdagangan), direkam Rantara dua kali sehari. Peta © OpenStreetMap,
        OpenFreeMap.
      </p>
    </>
  )
}
