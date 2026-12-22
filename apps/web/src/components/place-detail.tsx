import {
  CircleAlertIcon,
  ClockIcon,
  MapPinIcon,
  NavigationIcon,
  TagIcon,
  ThermometerIcon,
} from "lucide-react"
import type { ComponentType, ReactNode } from "react"

import { Button } from "@/components/ui/button"
import { placeName } from "@/components/route-detail"
import { describeAnomaly } from "@/lib/anomalies"
import type {
  Anomaly,
  MarketQuote,
  NetworkNode,
  PriceBasis,
  PriceIssue,
} from "@/lib/api"
import {
  CHAIN_NAMES,
  SOURCE_NAMES,
  formatDay,
  formatMinutes,
  formatPercent,
  formatRupiah,
  formatTemp,
} from "@/lib/format"
import type { RankedRoute } from "@/lib/routes"
import { unloadingStatus } from "@/lib/schedule"
import { cn } from "@/lib/utils"

const KIND: Record<string, string> = {
  market: "Pasar induk",
  producer: "Sentra produksi",
}

/** Routes touching a place: into a market, or out of a production area. Best first. */
export function routesAt(
  node: NetworkNode,
  routes: RankedRoute[]
): RankedRoute[] {
  return routes.filter(
    (r) =>
      (node.node_type === "market" ? r.destinationId : r.originId) === node.id
  )
}

/** Place view, top part (also the sheet's peek on phones). */
export function PlaceSummary({
  node,
  routes,
  now,
  onRoute,
}: {
  node: NetworkNode
  routes: RankedRoute[]
  now: Date
  onRoute: (id: string) => void
}) {
  const here = routesAt(node, routes)
  const best = here[0]
  const market = node.node_type === "market"
  const window = market ? best?.unloadingWindow : null
  const status = window ? unloadingStatus(window, now) : null
  return (
    <section aria-labelledby="place-title" className="flex flex-col gap-3">
      <div className="flex flex-col gap-0.5">
        <h2 id="place-title" className="rt-title">
          {placeName(node)}
        </h2>
        <p className="text-sm text-muted-foreground">
          {KIND[node.node_type] ?? node.node_type}
          {status && (
            <>
              {" · Bongkar muat: "}
              <span className={status.open ? "text-positive" : "text-warning"}>
                {status.open ? "Buka" : "Tutup"}
              </span>
              {status.open
                ? ` s.d. ${window!.split("–")[1]}`
                : `, mulai ${window!.split("–")[0]}`}
            </>
          )}
        </p>
      </div>
      {best && (
        <Button className="self-start" onClick={() => onRoute(best.id)}>
          <NavigationIcon data-icon="inline-start" />
          {market
            ? `Rute terbaik ke sini: dari ${best.originName}`
            : `Rute terbaik: ke ${best.destinationName}`}
        </Button>
      )}
    </section>
  )
}

/** Place view, the rest: facts as icon rows, the unloading day, and the routes. */
export function PlaceBody({
  node,
  routes,
  quote,
  anomalies,
  now,
  onRoute,
}: {
  node: NetworkNode
  routes: RankedRoute[]
  /** The market's quote from the ranking, with any price held back to be checked. */
  quote?: MarketQuote
  anomalies: Anomaly[]
  now: Date
  onRoute: (id: string) => void
}) {
  const here = routesAt(node, routes)
  const market = node.node_type === "market"
  const best = here[0]
  const price: PriceBasis | null | undefined = market
    ? best?.destinationPrice
    : best?.farmgatePrice
  const window =
    (market ? best?.unloadingWindow : null) ??
    quote?.unloading_window?.replaceAll(":", ".").replace("-", "–") ??
    null
  const peak =
    best?.peakWindow ??
    quote?.peak_window?.replaceAll(":", ".").replace("-", "–") ??
    null
  const temps = here
    .flatMap((r) => [r.tempMin, r.tempMax])
    .filter((t) => Number.isFinite(t))
  const flagged = price
    ? anomalies.filter(
        (a) =>
          a.price?.location.name === price.location_name &&
          a.price.source === price.source
      )
    : []
  const [lon, lat] = node.geometry.coordinates

  return (
    <div className="flex flex-col gap-5">
      <ul className="rt-facts">
        {quote?.price_issue && (
          <Fact icon={CircleAlertIcon}>
            <span>
              Harga grosir{" "}
              <span className="rt-figure">
                {formatRupiah(quote.price_issue.price)}
              </span>
              /kg perlu diperiksa
            </span>
            <span className="rt-facts__note">
              {describePriceIssue(quote.price_issue)} Pasar ini tidak dimasukkan
              ke peringkat sampai harganya diperbarui.
            </span>
          </Fact>
        )}
        {window && (
          <Fact icon={ClockIcon}>
            Jam bongkar muat {window} WIB
            {peak && <span>Jam ramai {peak} WIB</span>}
            <span className="rt-facts__note">
              Jam perkiraan, belum diperiksa ke pengelola. Muatan yang siap
              dijual setelah jam ramai dihitung dengan harga lebih rendah.
            </span>
          </Fact>
        )}
        {price && (
          <Fact icon={TagIcon}>
            <span>
              Harga {CHAIN_NAMES[price.chain_level]}{" "}
              <span className="rt-figure">{formatRupiah(price.price)}</span>/kg
            </span>
            <span className="rt-facts__note">
              {SOURCE_NAMES[price.source] ?? price.source} ·{" "}
              {price.location_name} · {formatDay(price.observed_on)}
            </span>
          </Fact>
        )}
        {temps.length > 0 && (
          <Fact icon={ThermometerIcon}>
            {formatTemp(Math.min(...temps), Math.max(...temps))} sepanjang rute{" "}
            {market ? "ke sini" : "dari sini"}
            <span className="rt-facts__note">
              Prakiraan per jam, menurut jam berangkat yang dipilih
            </span>
          </Fact>
        )}
        <Fact icon={MapPinIcon}>
          <span className="rt-figure font-normal">
            {lat.toFixed(4)}, {lon.toFixed(4)}
          </span>
        </Fact>
      </ul>

      {window && (
        <UnloadingDay window={window} peak={peak} routes={here} now={now} />
      )}

      <section aria-labelledby="place-routes" className="flex flex-col gap-1.5">
        <h3 id="place-routes" className="rt-eyebrow">
          {market ? "Rute ke sini" : "Rute dari sini"}
        </h3>
        {here.length === 0 && (
          <p className="text-sm text-muted-foreground">
            {quote?.price_issue
              ? "Belum ada rute yang dihitung karena harga pasar ini sedang diperiksa."
              : market
                ? "Belum ada rute yang dihitung: pasar ini belum punya harga grosir terbaru."
                : "Belum ada rute yang dihitung dari sini."}
          </p>
        )}
        <ul className="flex flex-col gap-0.5">
          {here.map((route) => (
            <li key={route.id}>
              <button
                type="button"
                className="rt-row"
                onClick={() => onRoute(route.id)}
              >
                <span className="flex min-w-0 flex-1 flex-col gap-0.5 text-left">
                  <span className="truncate font-medium">
                    {market ? route.originName : route.destinationName}
                  </span>
                  <span className="truncate text-xs text-muted-foreground">
                    Tiba {route.arrivesAt ?? "—"}
                    {route.waitH > 0
                      ? ` · tunggu ${formatMinutes(Math.round(route.waitH * 60))}`
                      : ` · susut ${formatPercent(route.spoilagePct)}`}
                  </span>
                </span>
                <span
                  className={cn(
                    "rt-figure text-sm",
                    route.rank === 1 && "text-positive"
                  )}
                >
                  {formatRupiah(route.netPerKg)}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </section>

      {flagged.length > 0 && (
        <section
          aria-labelledby="place-flags"
          className="flex flex-col gap-1.5"
        >
          <h3 id="place-flags" className="rt-eyebrow">
            Perlu diperiksa di {price?.location_name}
          </h3>
          <ul className="flex flex-col gap-2 text-sm">
            {flagged.map((a, i) => {
              const [headline, detail] = describeAnomaly(a)
              return (
                <li key={i} className="flex flex-col">
                  <span>{headline}</span>
                  <span className="text-xs text-muted-foreground">
                    {detail}
                  </span>
                </li>
              )
            })}
          </ul>
        </section>
      )}
    </div>
  )
}

function Fact({
  icon: Icon,
  children,
}: {
  icon: ComponentType
  children: ReactNode
}) {
  return (
    <li className="rt-facts__row">
      <span className="rt-facts__icon" aria-hidden="true">
        <Icon />
      </span>
      <span className="flex min-w-0 flex-col">{children}</span>
    </li>
  )
}

/**
 * The market's day in one strip, like a "busy hours" chart: unloading hours filled, the current
 * time, and when each route's truck arrives.
 */
function UnloadingDay({
  window,
  peak,
  routes,
  now,
}: {
  window: string
  peak: string | null
  routes: RankedRoute[]
  now: Date
}) {
  const span = (range: string) => {
    const [from, to] = range.split("–").map((t) => {
      const [h, m] = t.split(".").map(Number)
      return h + m / 60
    })
    return (hour: number) =>
      from === to ||
      (from < to ? hour >= from && hour < to : hour >= from || hour < to)
  }
  const open = span(window)
  const busy = peak ? span(peak) : () => false
  const nowHour = ((now.getUTCHours() + 7) % 24) + now.getUTCMinutes() / 60
  const arrivals = routes.flatMap((r) => {
    if (!r.arrivesAt) return []
    const [h, m] = r.arrivesAt.split(".").map(Number)
    return [{ id: r.id, hour: h + m / 60, waits: r.waitH > 0 }]
  })
  return (
    <section aria-labelledby="day-title" className="flex flex-col gap-2">
      <h3 id="day-title" className="rt-eyebrow">
        Jam pasar hari ini
      </h3>
      <div
        className="rt-day"
        role="img"
        aria-label={`Jam bongkar muat ${window}; titik = jam tiba truk`}
      >
        <div className="rt-day__bars">
          {Array.from({ length: 24 }, (_, hour) => (
            <span
              key={hour}
              className={cn(
                "rt-day__bar",
                open(hour + 0.5) && "is-open",
                busy(hour + 0.5) && "is-peak"
              )}
            />
          ))}
        </div>
        <span
          className="rt-day__now"
          style={{ left: `${(nowHour / 24) * 100}%` }}
        />
        {arrivals.map((a) => (
          <span
            key={a.id}
            className={cn("rt-day__arrival", a.waits && "is-waiting")}
            style={{ left: `${(a.hour / 24) * 100}%` }}
          />
        ))}
        <div className="rt-day__axis rt-figure" aria-hidden="true">
          {[0, 6, 12, 18, 24].map((h) => (
            <span key={h}>{String(h % 24).padStart(2, "0")}</span>
          ))}
        </div>
      </div>
      <p className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
        <span className="rt-key rt-key--open">Jam bongkar muat</span>
        {peak && <span className="rt-key rt-key--peak">Jam ramai</span>}
        <span className="rt-key rt-key--arrival">Truk tiba</span>
        <span className="rt-key rt-key--wait">Tiba, harus tunggu</span>
        <span className="rt-key rt-key--now">Sekarang</span>
      </p>
    </section>
  )
}

/** Why a market's price was held back, as one sentence. */
function describePriceIssue(issue: PriceIssue): string {
  if (issue.kind === "stale")
    return `Angkanya tidak berubah selama ${issue.unchanged_days} hari.`
  const direction = issue.deviation_pct < 0 ? "di bawah" : "di atas"
  return `Selisihnya ${Math.abs(Math.round(issue.deviation_pct))}% ${direction} median pasar lain (${formatRupiah(issue.median)}/kg).`
}
