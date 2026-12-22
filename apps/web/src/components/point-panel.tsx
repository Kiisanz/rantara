import { MapPinIcon, PackageIcon, StoreIcon } from "lucide-react"

import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { PointTripResult } from "@/hooks/use-rantara-data"
import type { Access, ExcludedOption, PointMode, TripLimits } from "@/lib/api"
import {
  formatKm,
  formatMinutes,
  formatPercent,
  formatRupiah,
} from "@/lib/format"
import { clock, shortMarketName } from "@/lib/routes"
import { cn } from "@/lib/utils"

/** One option in the list, whichever the mode. */
export interface PointOption {
  /** Producing area id (supply) or market id (sell). */
  id: string
  name: string
  /** Landed cost per usable kg (supply) or net value per kg (sell). */
  perKg: number
  driveH: number
  arrivesAt: string | null
  spoilagePct: number
  access: Access
  /** Node ids along the network part, in driving order. */
  path: string[]
  corridorId: string | null
  /** Farmgate price paid (supply only). */
  farmgate?: number
}

/** The options of a result, best first. */
export function pointOptions(result: PointTripResult | null): PointOption[] {
  if (!result) return []
  if (result.mode === "supply")
    return result.data.sources.map((source) => ({
      id: source.origin_id,
      name: source.origin_name.replace(" Production Area", ""),
      perKg: source.landed_cost_per_kg,
      driveH: source.drive_h,
      arrivesAt: clock(source.arrives_at),
      spoilagePct: source.spoilage_pct,
      access: source.access,
      path: source.path,
      corridorId: source.corridor_id,
      farmgate: source.farmgate_price.price,
    }))
  return result.data.outlets.map((outlet) => ({
    id: outlet.destination_id,
    name: shortMarketName(outlet.destination_name),
    perKg: outlet.net_per_kg,
    driveH: outlet.drive_h,
    arrivesAt: clock(outlet.arrives_at),
    spoilagePct: outlet.spoilage_pct,
    access: outlet.access,
    path: outlet.path.filter((node) => node !== "point"),
    corridorId: outlet.corridor_id,
  }))
}

const MODE_TEXT: Record<
  PointMode,
  { tab: string; best: string; unit: string; list: string }
> = {
  supply: {
    tab: "Pasok ke sini",
    best: "Sumber termurah",
    unit: "/kg layak pakai",
    list: "Sentra produksi, termurah lebih dulu",
  },
  sell: {
    tab: "Jual dari sini",
    best: "Pasar terbaik",
    unit: "/kg bersih",
    list: "Pasar induk, hasil terbaik lebih dulu",
  },
}

interface PointPanelProps {
  point: { lon: number; lat: number }
  mode: PointMode
  onModeChange: (mode: PointMode) => void
  limits: TripLimits
  onLimitsChange: (limits: TripLimits) => void
  result: PointTripResult | null
  /** HTTP status when the API refused the point. */
  error: number | null
  loading: boolean
  selectedId: string | null
  onSelect: (id: string) => void
}

/** Point view, top part: where the point is, the mode, and the best option. */
export function PointSummary({
  point,
  mode,
  onModeChange,
  result,
  error,
  loading,
}: PointPanelProps) {
  const best = pointOptions(result)[0]
  const text = MODE_TEXT[mode]
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-0.5">
        <h2 className="text-xl font-semibold tracking-tight">Titik dipilih</h2>
        <p className="text-sm text-muted-foreground">
          {result
            ? `Dekat ${nodeName(result.data.nearest)} · ${formatKm(result.data.nearest.straight_km)}`
            : `${point.lat.toFixed(4)}, ${point.lon.toFixed(4)}`}
        </p>
      </div>
      <Tabs
        value={mode}
        onValueChange={(value) => onModeChange(value as PointMode)}
      >
        <TabsList className="w-full">
          <TabsTrigger value="supply" className="flex-1">
            <PackageIcon data-icon="inline-start" />
            {MODE_TEXT.supply.tab}
          </TabsTrigger>
          <TabsTrigger value="sell" className="flex-1">
            <StoreIcon data-icon="inline-start" />
            {MODE_TEXT.sell.tab}
          </TabsTrigger>
        </TabsList>
      </Tabs>
      {error !== null ? (
        <p className="text-sm text-muted-foreground">{refusal(error)}</p>
      ) : best ? (
        <div
          className={cn(
            "flex items-baseline justify-between gap-3 transition-opacity",
            loading && "opacity-60"
          )}
        >
          <span className="flex min-w-0 flex-col">
            <span className="text-xs text-muted-foreground">{text.best}</span>
            <span className="truncate text-base font-semibold">
              {best.name}
            </span>
          </span>
          <span className="text-right">
            <span className="rt-figure text-lg font-semibold text-positive">
              {formatRupiah(best.perKg)}
            </span>
            <span className="block text-xs text-muted-foreground">
              {text.unit}
            </span>
          </span>
        </div>
      ) : loading ? (
        <Skeleton className="h-11 w-full" />
      ) : (
        <p className="text-sm text-muted-foreground">
          Tidak ada pilihan yang memenuhi batas yang dipilih.
        </p>
      )}
    </div>
  )
}

const HOUR_LIMITS = [
  { value: "all", label: "Semua" },
  { value: "4", label: "≤ 4 jam" },
  { value: "8", label: "≤ 8 jam" },
  { value: "12", label: "≤ 12 jam" },
]
const SPOILAGE_LIMITS = [
  { value: "all", label: "Semua" },
  { value: "2", label: "≤ 2%" },
  { value: "5", label: "≤ 5%" },
]

/** Point view, the rest: freshness limits, the options, and what was left out. */
export function PointBody({
  mode,
  limits,
  onLimitsChange,
  result,
  loading,
  selectedId,
  onSelect,
}: PointPanelProps) {
  const options = pointOptions(result)
  const excluded = result?.data.excluded ?? []
  // Options beyond the freshness limits are only counted; price problems are named.
  const outsideLimits = (item: ExcludedOption) =>
    item.kind === "too_long" || item.kind === "too_much_spoilage"
  const filtered = excluded.filter(outsideLimits).length
  const unpriced = excluded.filter((item) => !outsideLimits(item))
  const text = MODE_TEXT[mode]
  const access = options.find((o) => o.id === selectedId)?.access
  return (
    <div className="flex flex-col gap-5">
      <section className="flex flex-col gap-3" aria-label="Batas kesegaran">
        <LimitRow
          label="Lama di jalan"
          options={HOUR_LIMITS}
          value={limits.maxHours}
          onChange={(maxHours) => onLimitsChange({ ...limits, maxHours })}
        />
        <LimitRow
          label="Susut"
          options={SPOILAGE_LIMITS}
          value={limits.maxSpoilagePct}
          onChange={(maxSpoilagePct) =>
            onLimitsChange({ ...limits, maxSpoilagePct })
          }
        />
      </section>

      <section
        aria-labelledby="point-options"
        className={cn(
          "flex flex-col gap-1.5 transition-opacity",
          loading && "opacity-60"
        )}
      >
        <h3 id="point-options" className="rt-eyebrow">
          {text.list}
        </h3>
        {options.length === 0 && !loading && (
          <p className="text-sm text-muted-foreground">
            Belum ada pilihan untuk titik ini.
          </p>
        )}
        <ul className="flex flex-col gap-0.5">
          {options.map((option) => (
            <li key={option.id}>
              <button
                type="button"
                className={cn(
                  "rt-row",
                  option.id === selectedId && "is-selected"
                )}
                aria-pressed={option.id === selectedId}
                onClick={() => onSelect(option.id)}
              >
                <span className="flex min-w-0 flex-1 flex-col gap-0.5 text-left">
                  <span className="truncate font-medium">{option.name}</span>
                  <span className="truncate text-xs text-muted-foreground">
                    {[
                      formatMinutes(Math.round(option.driveH * 60)),
                      `susut ${formatPercent(option.spoilagePct)}`,
                      option.farmgate !== undefined &&
                        `petani ${formatRupiah(option.farmgate)}`,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </span>
                <span className="rt-figure text-sm font-semibold">
                  {formatRupiah(option.perKg)}
                </span>
              </button>
            </li>
          ))}
        </ul>
        {access && (
          <p className="flex gap-2 text-xs text-muted-foreground">
            <MapPinIcon
              aria-hidden="true"
              className="mt-0.5 size-3.5 shrink-0"
            />
            <span>
              Ruas antara titik dan {nodeName(access)} (
              {formatKm(access.road_km)}) diperkirakan dari jarak garis lurus,
              belum mengikuti jalan.
              {mode === "supply"
                ? " Biaya per kg menghitung harga beli di petani, ongkos angkut, bongkar muat, susut, dan barang yang ditolak."
                : " Nilai per kg dihitung setelah ongkos angkut, susut, dan barang yang ditolak."}
            </span>
          </p>
        )}
      </section>

      {excluded.length > 0 && (
        <section
          aria-labelledby="point-excluded"
          className="flex flex-col gap-1.5"
        >
          <h3 id="point-excluded" className="rt-eyebrow">
            Tidak dihitung
          </h3>
          {filtered > 0 && (
            <p className="text-sm text-muted-foreground">
              {filtered} {mode === "supply" ? "sentra" : "pasar"} di luar batas
              kesegaran yang dipilih.
            </p>
          )}
          <ul className="flex flex-col gap-1 text-sm">
            {unpriced.map((item) => (
              <li key={item.id} className="flex justify-between gap-3">
                <span className="truncate">
                  {shortMarketName(item.name.replace(" Production Area", ""))}
                </span>
                <span className="shrink-0 text-xs text-muted-foreground">
                  {exclusionText(item)}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  )
}

function LimitRow({
  label,
  options,
  value,
  onChange,
}: {
  label: string
  options: { value: string; label: string }[]
  value: number | undefined
  onChange: (value: number | undefined) => void
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-xs text-muted-foreground">{label}</span>
      <ToggleGroup
        variant="outline"
        size="sm"
        value={[value === undefined ? "all" : String(value)]}
        onValueChange={(next: string[]) => {
          const picked = next[0]
          if (!picked) return
          onChange(picked === "all" ? undefined : Number(picked))
        }}
        aria-label={label}
      >
        {options.map((option) => (
          <ToggleGroupItem key={option.value} value={option.value}>
            {option.label}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </div>
  )
}

function nodeName(access: Access): string {
  return access.node_type === "waypoint"
    ? access.node_name
    : shortMarketName(access.node_name.replace(" Production Area", ""))
}

function refusal(status: number): string {
  if (status === 400)
    return "Titik ini terlalu jauh dari jaringan rute (lebih dari 30 km dari sentra, pasar, atau jalur terdekat). Pilih titik di Pulau Jawa yang lebih dekat ke jalur."
  if (status === 404)
    return "Belum ada rute yang bisa dihitung untuk titik ini."
  return "Data untuk titik ini belum bisa dimuat. Coba lagi sebentar lagi."
}

function exclusionText(item: ExcludedOption): string {
  switch (item.kind) {
    case "price_check":
      return "harga perlu diperiksa"
    default:
      return "belum ada harga terbaru"
  }
}
