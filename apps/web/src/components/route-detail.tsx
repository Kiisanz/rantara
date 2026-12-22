import { Separator } from "@/components/ui/separator"
import { StatGrid } from "@/components/stat-grid"
import type { Leg, NetworkNode } from "@/lib/api"
import {
  RAIN_NAMES,
  SOURCE_NAMES,
  formatRain,
  formatDay,
  formatKm,
  formatMinutes,
  formatPercent,
  formatRupiah,
  formatTemp,
} from "@/lib/format"
import type { RankedRoute } from "@/lib/routes"
import { clock, shortMarketName } from "@/lib/routes"
import { cn } from "@/lib/utils"

/** Route view, top part (also the sheet's peek on phones): name, net value, key figures. */
export function RouteSummary({
  route,
  total,
}: {
  route: RankedRoute
  total: number
}) {
  return (
    <section aria-labelledby="route-title" className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <h2 id="route-title" className="rt-title">
          {route.originName} → {route.destinationName}
        </h2>
        <p className="flex items-baseline gap-2 text-sm text-muted-foreground">
          <span
            className={cn(
              "rt-figure text-2xl",
              route.rank === 1 && "text-positive"
            )}
          >
            {formatRupiah(route.netPerKg)}
          </span>
          <span>
            bersih per kg · peringkat {route.rank} dari {total}
          </span>
        </p>
      </div>
      <StatGrid
        stats={[
          {
            label: "Tiba",
            value: route.arrivesAt ?? "—",
            note: formatKm(route.distanceKm),
          },
          route.waitH > 0
            ? {
                label: "Bongkar muat",
                value: route.unloadingWindow?.split("–")[0] ?? "—",
                note: `Tunggu ${formatMinutes(Math.round(route.waitH * 60))}`,
                tone: "warning",
              }
            : { label: "Bongkar muat", value: "Segera", note: "Tanpa tunggu" },
          {
            label: "Cuaca jalan",
            value: formatTemp(route.tempMin, route.tempMax),
            note:
              route.rain !== "none"
                ? RAIN_NAMES[route.rain]
                : route.tempForecast
                  ? "Prakiraan, kering"
                  : "Perkiraan umum",
          },
          {
            label: "Susut",
            value: formatPercent(route.spoilagePct),
            note:
              route.grade === "A" ? undefined : `Turun ke grade ${route.grade}`,
            tone: route.grade === "A" ? undefined : "warning",
          },
        ]}
      />
    </section>
  )
}

/** Route view, the rest: the trip leg by leg and where the money goes. */
export function RouteBody({
  route,
  nodes,
  onPlace,
}: {
  route: RankedRoute
  nodes: NetworkNode[]
  onPlace: (id: string) => void
}) {
  const names = new Map(nodes.map((n) => [n.id, placeName(n)]))
  const name = (id: string) => names.get(id) ?? id
  return (
    <div className="flex flex-col gap-5">
      <section aria-labelledby="trip-title" className="flex flex-col gap-2">
        <h3 id="trip-title" className="rt-eyebrow">
          Perjalanan
        </h3>
        <ol className="rt-timeline">
          {timelineItems(route, name).map((item) =>
            item.kind === "stop" ? (
              <TimelineStop
                key={item.key}
                time={item.time}
                label={item.label}
                note={item.note}
              />
            ) : (
              <li
                key={item.key}
                className="rt-timeline__leg"
                data-kind={item.wait ? "wait" : "drive"}
              >
                {item.text}
                {item.rain && (
                  <span className="rt-timeline__rain">{item.rain}</span>
                )}
              </li>
            )
          )}
        </ol>
      </section>

      <section aria-labelledby="money-title" className="flex flex-col gap-2">
        <h3 id="money-title" className="rt-eyebrow">
          Rincian per kg
        </h3>
        <Rows rows={moneyRows(route)} />
        <Separator />
        <div className="flex justify-between gap-4 text-sm font-medium">
          <span>Bersih</span>
          <span className="rt-figure">{formatRupiah(route.netPerKg)}/kg</span>
        </div>
        <p className="text-xs text-muted-foreground">
          Harga grosir{" "}
          {SOURCE_NAMES[route.destinationPrice.source] ??
            route.destinationPrice.source}{" "}
          {route.destinationPrice.location_name},{" "}
          {formatDay(route.destinationPrice.observed_on)}. Simulasi{" "}
          {(route.qtyKg / 1000).toLocaleString("id-ID")} ton grade A; tarif tol
          dan ongkos masih perkiraan.
        </p>
      </section>

      <div className="flex flex-col gap-1">
        <PlaceLink
          label={`Pasar ${route.destinationName}`}
          onClick={() => onPlace(route.destinationId)}
        />
        <PlaceLink
          label={`Sentra ${route.originName}`}
          onClick={() => onPlace(route.originId)}
        />
      </div>
    </div>
  )
}

type TimelineItem =
  | {
      kind: "stop"
      key: string
      time: string | null
      label: string
      note?: string
    }
  | { kind: "leg"; key: string; text: string; rain?: string; wait: boolean }

/** `Hujan sedang 6 mm/j · peluang 80% · +12 m`, for a leg with rain. */
function rainNote(leg: Leg): string | undefined {
  if (leg.rain === "none" || leg.precip_mm == null) return undefined
  return [
    `${RAIN_NAMES[leg.rain]} ${formatRain(leg.precip_mm)}`,
    leg.precip_prob_pct != null &&
      `peluang ${Math.round(leg.precip_prob_pct)}%`,
    leg.rain_delay_min > 0 && `+${formatMinutes(leg.rain_delay_min)}`,
  ]
    .filter(Boolean)
    .join(" · ")
}

/** Stops and the legs between them, flat, for one ordered list. */
function timelineItems(
  route: RankedRoute,
  name: (id: string) => string
): TimelineItem[] {
  const items: TimelineItem[] = []
  route.timeline.forEach((leg, index) => {
    if (index === 0)
      items.push({
        kind: "stop",
        key: "start",
        time: clock(leg.starts_at),
        label: name(leg.from_node),
        note: "Berangkat",
      })
    // Times from the API where it has them (next leg's start, arrival), so rounded leg
    // durations never drift from the arrival shown above.
    const next = route.timeline[index + 1]
    const end =
      clock(next?.starts_at ?? null) ??
      (leg.kind === "drive" ? route.arrivesAt : null) ??
      clock(addHours(leg.starts_at, leg.duration_h))
    if (leg.kind === "wait") {
      items.push({
        kind: "leg",
        key: `wait-${index}`,
        text: `Tunggu ${formatMinutes(Math.round(leg.duration_h * 60))} hingga jam bongkar muat`,
        rain: rainNote(leg),
        wait: true,
      })
      items.push({
        kind: "stop",
        key: `unload-${index}`,
        time: end,
        label: "Bongkar muat",
      })
      return
    }
    items.push({
      kind: "leg",
      key: `leg-${index}`,
      text: [
        formatMinutes(Math.round(leg.duration_h * 60)),
        formatTemp(leg.temp_c),
        leg.toll_cost > 0 && "tol",
        leg.ascent_m >= 300 &&
          `naik ${Math.round(leg.ascent_m).toLocaleString("id-ID")} m`,
      ]
        .filter(Boolean)
        .join(" · "),
      rain: rainNote(leg),
      wait: false,
    })
    items.push({
      kind: "stop",
      key: `stop-${index}`,
      time: end,
      label: name(leg.to_node),
      note: leg.to_node === route.destinationId ? "Tiba" : undefined,
    })
  })
  return items
}

function TimelineStop({
  time,
  label,
  note,
}: {
  time: string | null
  label: string
  note?: string
}) {
  return (
    <li className="rt-timeline__stop">
      <span className="rt-timeline__time rt-figure">{time ?? ""}</span>
      <span className="rt-timeline__dot" aria-hidden="true" />
      <span className="min-w-0 truncate font-medium">{label}</span>
      {note && <span className="text-xs text-muted-foreground">{note}</span>}
    </li>
  )
}

function PlaceLink({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button type="button" className="rt-row justify-between" onClick={onClick}>
      <span>{label}</span>
      <span className="text-muted-foreground" aria-hidden="true">
        ›
      </span>
    </button>
  )
}

export interface MoneyRow {
  label: string
  /** Per kg, signed, e.g. `− Rp9/kg`. */
  value: string
  /** What it comes from, e.g. the whole truck's toll. */
  note?: string
}

/**
 * Where a kilogram's price goes. Trip costs are paid per truck, so each shows the truck total
 * and the load it is spread over: "Rp9/kg" alone reads like a mistake.
 */
const formatHoursLate = (hours: number) =>
  hours < 1
    ? `${Math.round(hours * 60)} m`
    : `${hours.toLocaleString("id-ID", { maximumFractionDigits: 1 })} j`

function moneyRows(route: RankedRoute): MoneyRow[] {
  const ton = route.qtyKg / 1000
  const load = ton === 1 ? "1 ton" : `${ton.toLocaleString("id-ID")} ton`
  const perTruck = (perKg: number) =>
    `${formatRupiah(perKg * route.qtyKg)} per ${load}`
  const minus = (perKg: number) => `− ${formatRupiah(perKg)}/kg`
  const queue =
    route.costPerKg -
    route.distanceCostPerKg -
    route.tollPerKg -
    route.climbPerKg
  return [
    {
      label: "Harga grosir di tujuan",
      value: `${formatRupiah(route.wholesalePrice)}/kg`,
      note: `${SOURCE_NAMES[route.destinationPrice.source] ?? route.destinationPrice.source} ${route.destinationPrice.location_name}`,
    },
    ...(route.peakDiscountPerKg > 0
      ? [
          {
            label: "Tiba setelah jam ramai",
            value: minus(route.peakDiscountPerKg),
            note: `Lewat ${formatHoursLate(route.hoursLate)} dari ${route.peakWindow} · −${route.peakDiscountPct}%`,
          },
        ]
      : []),
    {
      label:
        route.grade === "A"
          ? "Susut dan reject"
          : `Susut, reject, grade ${route.grade}`,
      value: minus(route.lossPerKg),
      note: `Susut ${formatPercent(route.spoilagePct)} + reject 5%`,
    },
    {
      label: "Ongkos jarak",
      value: minus(route.distanceCostPerKg),
      note: `${perTruck(route.distanceCostPerKg)} · ${formatKm(route.distanceKm)}`,
    },
    ...(route.tollPerKg > 0
      ? [
          {
            label: "Tol",
            value: minus(route.tollPerKg),
            note: `${perTruck(route.tollPerKg)} · gol. I, perkiraan`,
          },
        ]
      : []),
    {
      label: "BBM tanjakan",
      value: minus(route.climbPerKg),
      note: `${perTruck(route.climbPerKg)} · naik ${Math.round(route.ascentM).toLocaleString("id-ID")} m`,
    },
    {
      label: "Antre dan bongkar muat",
      value: minus(queue),
      note: perTruck(queue),
    },
  ]
}

export function Rows({ rows }: { rows: MoneyRow[] }) {
  return (
    <dl className="flex flex-col gap-2.5 text-sm">
      {rows.map((row) => (
        <div key={row.label} className="flex items-start justify-between gap-4">
          <dt className="flex min-w-0 flex-col">
            <span className="text-muted-foreground">{row.label}</span>
            {row.note && (
              <span className="text-xs text-pretty text-muted-foreground/70">
                {row.note}
              </span>
            )}
          </dt>
          <dd className="rt-figure text-right">{row.value}</dd>
        </div>
      ))}
    </dl>
  )
}

export function placeName(node: NetworkNode): string {
  return shortMarketName(node.name).replace(" Production Area", "")
}

/** Adds hours to a local `YYYY-MM-DDTHH:MM` time, staying in local wall-clock terms. */
function addHours(local: string | null, hours: number): string | null {
  if (!local) return null
  const date = new Date(`${local}:00Z`)
  date.setTime(date.getTime() + Math.round(hours * 60) * 60000)
  return date.toISOString().slice(0, 16)
}
